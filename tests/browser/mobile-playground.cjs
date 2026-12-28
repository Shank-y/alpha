const assert=require("node:assert/strict"),fs=require("node:fs"),path=require("node:path"),http=require("node:http");
const {chromium,webkit}=require("playwright");
const root=path.resolve(process.argv[2]||"target/playground");
const types={"index.html":"text/html","style.css":"text/css","main.js":"application/javascript","worker.js":"application/javascript","alpha_lang.wasm":"application/wasm","alpha_playground.wasm":"application/wasm","build-info.json":"application/json"};
const pause=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn){for(let i=0;i<240;i++){if(await fn())return;await pause(50)}throw Error("timed out")}
const server=http.createServer((req,res)=>{
  const name=req.url==="/"? "index.html":req.url.slice(1).split("?")[0];
  if(!Object.hasOwn(types,name)){res.writeHead(404);res.end();return}
  res.writeHead(200,{"Content-Type":types[name],"Cache-Control":"no-store"});
  res.end(fs.readFileSync(path.join(root,name)));
});
async function test(browser,origin,width,height,name){
  const context=await browser.newContext({viewport:{width,height},isMobile:true,hasTouch:true,deviceScaleFactor:2,acceptDownloads:true});
  const page=await context.newPage(),errors=[],external=[];
  try{
    page.on("pageerror",e=>errors.push(e.message));page.on("request",r=>{if(/^https?:/.test(r.url())&&!r.url().startsWith(origin))external.push(r.url())});
    const btn=name=>page.getByRole("button",{name,exact:true});
    const shown=async id=>assert.equal(await page.locator("#"+id).isVisible(),true);
    const only=async id=>{
      for(const p of ["work-panel","library-panel","output-panel"])assert.equal(await page.locator("#"+p).isVisible(),p===id);
      const nav=page.locator("#mobile-nav button[data-panel='"+id+"']");
      assert.equal(await nav.getAttribute("aria-pressed"),"true");
      const overflow=await page.evaluate(()=>document.documentElement.scrollWidth>window.innerWidth);
      assert.equal(overflow,false,"page must not have horizontal overflow");
      assert.equal(await page.locator("#mobile-nav button").evaluateAll(bs=>bs.every(b=>b.getBoundingClientRect().height>=44)),true);
    };
    const status=t=>until(async()=>(await page.locator("#result-status").innerText()).includes(t));
    const output=t=>until(async()=>(await page.locator("#output").innerText()).includes(t));
    await page.goto(origin);
    await until(async()=>(await page.locator("#runtime-status").innerText()).includes("ready"));
    await only("work-panel");
    // A keyboard user can switch sections and the hidden regions leave the tab order.
    await btn("Modules").focus();await page.keyboard.press("Enter");await only("library-panel");
    assert.equal(await btn("Modules").evaluate(el=>document.activeElement===el),true);
    await btn("Code").focus();await page.keyboard.press("Enter");await only("work-panel");
    assert.equal(await page.locator("#source").evaluate(e=>Number.parseFloat(getComputedStyle(e).fontSize)>=16),true);
    await page.locator("#example").selectOption("math");await page.locator("#inputs").fill("21");
    await btn("Run program").tap();await only("output-panel");await status("Execution complete");await output("42");
    await btn("Code").tap();await only("work-panel");assert.equal(await page.locator("#inputs").inputValue(),"21");
    await btn("Convert format").tap();await status("Conversion complete");await until(async()=>(await page.locator("#format").inputValue())==="model");await only("work-panel");
    await btn("Run program").tap();await status("Execution complete");await output("42");
    await btn("Code").tap();await page.locator("#format").selectOption("core");
    await page.locator("#source").fill("Show 1\nShow +");await btn("Validate").tap();
    await only("output-panel");await status("Line 2:");
    await btn("Modules").tap();await only("library-panel");
    await page.locator("#module-search").fill("calculator");
    await page.locator(".module-row").filter({hasText:/Basic calculator/}).first().tap();
    await until(async()=>(await page.locator("#module-id").innerText()).includes("MODULE.CALCULATOR"));
    await page.locator("#module-name").fill("Phone calculator");await page.locator("#theme").selectOption("dark");
    await btn("Generate into editor").tap();await until(async()=>(await page.locator("#source").inputValue()).includes("Phone calculator"));
    await only("work-panel");
    assert.match(await page.locator("#editor-message").innerText(),/generated/i);
    await btn("Build & preview").tap();await only("output-panel");
    const iframe=page.locator("#preview-shell iframe");
    await iframe.waitFor({timeout:15000});
    assert.equal(await iframe.getAttribute("sandbox"),"allow-scripts allow-forms");
    const frame=page.frameLocator("#preview-shell iframe");
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:10000});
    await frame.getByRole("heading",{name:"Phone calculator"}).waitFor();
    await frame.getByLabel("a",{exact:true}).fill("8.5");await frame.getByLabel("b",{exact:true}).fill("2");
    await frame.getByLabel("operation",{exact:true}).selectOption("multiply");
    await frame.getByRole("button",{name:"Run",exact:true}).tap();
    await until(async()=>(await frame.locator("main").innerText()).includes("17"));
    await only("output-panel");
    if(process.env.ALPHA_MOBILE_SCREENSHOT&&width===390)await page.screenshot({path:process.env.ALPHA_MOBILE_SCREENSHOT,fullPage:false});
    const download=page.waitForEvent("download");await btn("Download HTML").tap();
    assert.equal((await download).suggestedFilename(),"alpha-app.html");
    await btn("Close preview").tap();assert.equal(await iframe.count(),0);

    // Stop in Results must work, even while the compiler worker is starting.
    await btn("Code").tap();await page.locator("#format").selectOption("core");
    await page.locator("#source").fill("While TRUE\n    Let x is 1");
    await page.route("**/alpha_playground.wasm",async route=>{await pause(900);try{await route.continue()}catch(_){}});
    // Stop an ordinary run during startup with a separate new page.
    const second=await context.newPage();
    await second.route("**/alpha_playground.wasm",async route=>{await pause(900);try{await route.continue()}catch(_){}});
    await second.goto(origin);
    await second.locator("#example").selectOption("hello");
    await second.getByRole("button",{name:"Run program",exact:true}).tap();
    await second.getByRole("button",{name:"Stop execution",exact:true}).tap();
    await until(async()=>(await second.locator("#result-status").innerText()).includes("Stopped"));
    await second.getByRole("button",{name:"Code",exact:true}).tap();
    await second.getByRole("button",{name:"Run program",exact:true}).tap();
    await until(async()=>(await second.locator("#result-status").innerText()).includes("Execution complete"));
    await second.close();

    // Tablet/desktop width exposes all three panels; switching back preserves work.
    await page.setViewportSize({width:900,height:800});
    // CSS visibility updates before the matchMedia change event updates hidden
    // attributes. Wait for both conditions, rather than racing browser layout.
    await until(async()=>!(await page.locator("#mobile-nav").isVisible()) &&
      (await Promise.all(["work-panel","library-panel","output-panel"].map(id=>page.locator("#"+id).isVisible()))).every(Boolean));
    for(const id of ["work-panel","library-panel","output-panel"])await shown(id);
    await page.setViewportSize({width:667,height:375});
    await until(async()=>await page.locator("#mobile-nav").isVisible() &&
      await page.locator("#work-panel").isVisible() && !(await page.locator("#library-panel").isVisible()) && !(await page.locator("#output-panel").isVisible()));
    await only("work-panel");
    await page.setViewportSize({width,height});
    await until(async()=>await page.locator("#mobile-nav").isVisible() &&
      await page.locator("#work-panel").isVisible() && !(await page.locator("#library-panel").isVisible()) && !(await page.locator("#output-panel").isVisible()));
    await only("work-panel");
    assert.match(await page.locator("#source").inputValue(),/While TRUE/);
    assert.deepEqual(external,[]);assert.deepEqual(errors,[]);
    console.log(name,width,height,"touch workflow, accessible section controls, no page overflow, real calculator, export, stop/restart and resize passed");
  }finally{await context.close()}
}
(async()=>{
  try{
    await new Promise(resolve=>server.listen(0,"127.0.0.1",resolve));
    const origin="http://127.0.0.1:"+server.address().port;
    const browser=await chromium.launch({headless:true,...(process.env.ALPHA_CHROMIUM_PATH?{executablePath:process.env.ALPHA_CHROMIUM_PATH,args:["--no-sandbox"]}:{})});
    try{await test(browser,origin,390,844,"Chromium");await test(browser,origin,320,640,"Chromium");}finally{await browser.close()}
    if(process.env.ALPHA_TEST_WEBKIT==="1"){
      const browser=await webkit.launch({headless:true});
      try{await test(browser,origin,390,844,"WebKit")}finally{await browser.close()}
    }
  }finally{server.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
