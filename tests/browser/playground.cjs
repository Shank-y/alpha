const assert=require("node:assert/strict"),fs=require("node:fs"),path=require("node:path"),http=require("node:http");
const {chromium}=require("playwright");
const root=path.resolve(process.argv[2]||"target/playground");
const types={"index.html":"text/html","style.css":"text/css","main.js":"application/javascript","worker.js":"application/javascript","alpha_lang.wasm":"application/wasm","alpha_playground.wasm":"application/wasm","build-info.json":"application/json"};
const delay=ms=>new Promise(r=>setTimeout(r,ms));
async function until(fn){for(let i=0;i<160;i++){if(await fn())return;await delay(50)}throw Error("timed out")}
const server=http.createServer((req,res)=>{
  const name=req.url==="/"?"index.html":req.url.slice(1).split("?")[0];
  if(!Object.hasOwn(types,name)){res.writeHead(404);res.end();return}
  res.writeHead(200,{"Content-Type":types[name],"Cache-Control":"no-store"});
  res.end(fs.readFileSync(path.join(root,name)));
});
(async()=>{
  let browser;
  try{
    // Confirm the actual emitted Wasm assets have a finite linear-memory cap.
    for(const name of ["alpha_lang.wasm","alpha_playground.wasm"]){
      const {instance}=await WebAssembly.instantiate(fs.readFileSync(path.join(root,name)),{});
      assert.throws(()=>instance.exports.memory.grow(2049),RangeError);
    }
    await new Promise(resolve=>server.listen(0,"127.0.0.1",resolve));
    const origin="http://127.0.0.1:"+server.address().port;
    browser=await chromium.launch({headless:true,...(process.env.ALPHA_CHROMIUM_PATH?{executablePath:process.env.ALPHA_CHROMIUM_PATH,args:["--no-sandbox"]}:{})});
    const page=await browser.newPage({viewport:{width:1440,height:900},acceptDownloads:true});
    const errors=[],external=[];page.on("pageerror",e=>errors.push(e.message));page.on("request",r=>{if(/^https?:/.test(r.url())&&!r.url().startsWith(origin))external.push(r.url())});
    const button=name=>page.getByRole("button",{name,exact:true});
    const status=async t=>until(async()=>(await page.locator("#result-status").innerText()).includes(t));
    const output=async t=>until(async()=>(await page.locator("#output").innerText()).includes(t));
    await page.goto(origin);await until(async()=>(await page.locator("#runtime-status").innerText()).includes("ready"));
    await page.locator("#format").selectOption("core");await page.locator("#source").fill('Program "Welcome to Alpha"\nShow "Hello, Alpha!"\nShow sum([2, 3, 5])');
    await button("Run program").click();await status("Execution complete");await output("Hello, Alpha!");await output("10");
    await page.locator("#example").selectOption("math");await page.locator("#inputs").fill("21");
    await button("Run program").click();await status("Execution complete");await output("42");
    await button("Convert format").click();await status("Conversion complete");assert.equal(await page.locator("#format").inputValue(),"model");
    await button("Run program").click();await status("Execution complete");await output("42");
    await page.locator("#format").selectOption("core");await page.locator("#source").fill("Show 1\nShow +");
    await button("Validate").click();await status("Line 2:");
    await page.locator("#source").fill('Show host_read_text("fictional")');await button("Run program").click();await status("host call limit");
    await page.locator("#source").fill("While TRUE\n    Let x is 1");await button("Run program").click();await status("budget exhausted");

    await page.locator("#module-search").fill("calculator");
    await page.locator(".module-row").filter({hasText:/Basic calculator/}).first().click();
    await until(async()=>(await page.locator("#module-id").innerText()).includes("MODULE.CALCULATOR"));
    await page.locator("#module-name").fill("Studio calculator");await page.locator("#theme").selectOption("dark");
    await button("Generate into editor").click();
    await until(async()=>(await page.locator("#source").inputValue()).includes("Studio calculator"));
    await button("Build & preview").click();
    const iframe=page.locator("#preview-shell iframe");
    await iframe.waitFor({timeout:15000});
    assert.equal(await iframe.getAttribute("sandbox"),"allow-scripts allow-forms");
    const frame=page.frameLocator("#preview-shell iframe");
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:10000});
    await frame.getByRole("heading",{name:"Studio calculator"}).waitFor();
    await frame.getByLabel("a",{exact:true}).fill("8.5");await frame.getByLabel("b",{exact:true}).fill("2");
    await frame.getByLabel("operation",{exact:true}).selectOption("multiply");
    await frame.getByRole("button",{name:"Run",exact:true}).click();
    await until(async()=>(await frame.locator("main").innerText()).includes("17"));
    const file=page.waitForEvent("download");await button("Download HTML").click();assert.equal((await file).suggestedFilename(),"alpha-app.html");
    if(process.env.ALPHA_PLAYGROUND_SCREENSHOT)await page.screenshot({path:process.env.ALPHA_PLAYGROUND_SCREENSHOT,fullPage:true});
    await button("Close preview").click();assert.equal(await iframe.count(),0);

    // Local form actions work in the sandbox; ordinary form navigation is
    // disabled by the generated app and parent Content Security Policies.
    await page.locator("#module-search").fill("form-builder");
    await page.locator(".module-row").filter({hasText:/Form builder/}).first().click();
    await until(async()=>(await page.locator("#module-id").innerText()).includes("MODULE.FORM_BUILDER"));
    await button("Generate into editor").click();
    await until(async()=>(await page.locator("#module-message").innerText()).includes("generated"));
    await button("Build & preview").click();
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:10000});
    await frame.getByLabel("Name",{exact:true}).fill("Fictional");
    await frame.getByLabel("Email",{exact:true}).fill("fictional@example.invalid");
    await frame.getByRole("button",{name:"Submit",exact:true}).click();
    await until(async()=>(await frame.locator("main").innerText()).includes("Submitted locally"));
    await button("Close preview").click();

    // Stop must reject work even during worker initialization, and restart cleanly.
    const second=await browser.newPage({viewport:{width:1440,height:900}});
    let hold=true;
    await second.route("**/alpha_playground.wasm",async route=>{if(hold)await delay(1500);try{await route.continue()}catch(_){}});
    await second.goto(origin);
    await second.locator("#example").selectOption("hello");
    await second.getByRole("button",{name:"Run program",exact:true}).click();
    await second.getByRole("button",{name:"Stop",exact:true}).click();
    await until(async()=>(await second.locator("#result-status").innerText()).includes("Stopped"));
    hold=false;
    await second.getByRole("button",{name:"Run program",exact:true}).click();
    await until(async()=>(await second.locator("#result-status").innerText()).includes("Execution complete"));
    assert.deepEqual(external,[]);assert.deepEqual(errors,[]);
    console.log("Desktop Alpha Studio: actual Wasm compile/run, model conversion, diagnostics, denied host, loop bound, module and calculator sandbox preview, download, stop/restart, memory ceiling passed");
  }finally{if(browser)await browser.close();server.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
