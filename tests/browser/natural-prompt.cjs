const assert=require("node:assert/strict"),fs=require("node:fs"),path=require("node:path"),http=require("node:http");
const {chromium,webkit}=require("playwright");
const root=path.resolve(process.argv[2]||"target/playground");
const types={"index.html":"text/html","style.css":"text/css","main.js":"application/javascript","worker.js":"application/javascript","alpha_lang.wasm":"application/wasm","alpha_playground.wasm":"application/wasm"};
const server=http.createServer((req,res)=>{
  const name=req.url==="/"? "index.html":req.url.slice(1).split("?")[0];
  if(!Object.hasOwn(types,name)){res.writeHead(404);res.end();return}
  res.writeHead(200,{"Content-Type":types[name],"Cache-Control":"no-store"});
  res.end(fs.readFileSync(path.join(root,name)));
});
const exact="create A  page\nheading\nalpha works\nthan space 4 cm\nthan alpha is good sub heading";
async function test(browser,origin,viewport,mobile,name){
  const context=await browser.newContext({viewport,hasTouch:mobile,isMobile:mobile,acceptDownloads:true});
  try {
    const page=await context.newPage(),errors=[],external=[];
    page.on("pageerror",e=>errors.push(e.message));
    page.on("request",r=>{if(/^https?:/.test(r.url())&&!r.url().startsWith(origin+"/"))external.push(r.url())});
    await page.goto(origin);await page.waitForFunction(()=>document.querySelector("#runtime-status").innerText.includes("ready"),null,{timeout:25000});
    assert.equal(await page.locator("#format").inputValue(),"prompt");
    await page.locator("#source").fill(exact);
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#result-status").textContent.includes("Prompt compiled"),null,{timeout:25000});
    const frame=page.frameLocator("#preview-shell iframe");
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:25000});
    const heading=frame.getByRole("heading",{name:"Alpha Works",exact:true});
    const sub=frame.getByRole("heading",{name:"Alpha is good",exact:true});
    await heading.waitFor();await sub.waitFor();
    const gap=await heading.evaluate(h=>h.nextElementSibling.nextElementSibling.getBoundingClientRect().top-h.getBoundingClientRect().bottom);
    assert.ok(Math.abs(gap-151)<=1,"Expected 151 CSS px actual gap, got "+gap);
    assert.equal(await heading.evaluate(h=>h.tagName),"H1");
    assert.equal(await sub.evaluate(h=>h.tagName),"H2");
    assert.match(await page.locator("#output").innerText(),/Function APP_VIEW/);
    assert.equal(await page.locator("#preview-shell iframe").getAttribute("sandbox"),"allow-scripts allow-forms");
    if(process.env.ALPHA_PROMPT_SCREENSHOT)await page.screenshot({path:process.env.ALPHA_PROMPT_SCREENSHOT+"-"+name+"-"+viewport.width+".png"});
    await page.getByRole("button",{name:"Close preview",exact:true}).click();
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    // Real user regression: a two-line property/value fragment builds without a heading.
    await page.locator("#source").fill("Background\nRed");
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:25000});
    const bg=await frame.locator("#alpha-root > :first-child").evaluate(e=>({color:getComputedStyle(e).backgroundColor,width:e.getBoundingClientRect().width,height:e.getBoundingClientRect().height,viewportWidth:innerWidth,viewportHeight:innerHeight,left:e.getBoundingClientRect().left,top:e.getBoundingClientRect().top}));
    assert.equal(bg.color,"rgb(255, 0, 0)");
    assert.equal(bg.left,0);assert.equal(bg.top,0);
    assert.ok(bg.width>=bg.viewportWidth-1 && bg.height>=bg.viewportHeight-1,JSON.stringify(bg));
    await page.locator("#verification-summary").filter({hasText:"Intent verified"}).waitFor();
    await page.locator("#refine-input").fill("make it blue");
    await page.getByRole("button",{name:"Apply change",exact:true}).click();
    await page.getByRole("button",{name:"Page background",exact:true}).waitFor();
    assert.equal(await frame.locator("#alpha-root > :first-child").evaluate(e=>getComputedStyle(e).backgroundColor),"rgb(255, 0, 0)");
    await page.getByRole("button",{name:"Page background",exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#refine-message").textContent.includes("Change applied and verified"));
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:25000});
    assert.equal(await frame.locator("#alpha-root > :first-child").evaluate(e=>getComputedStyle(e).backgroundColor),"rgb(0, 0, 255)");
    await page.locator("#refine-input").fill("add a heading called Hello");
    await page.getByRole("button",{name:"Apply change",exact:true}).click();
    await frame.getByRole("heading",{name:"Hello",exact:true}).waitFor();
    await page.locator("#refine-input").fill("Set the padding to 24px and font size 20px and content gap 12px");
    await page.getByRole("button",{name:"Apply change",exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#refine-message").textContent.includes("Change applied and verified"));
    await frame.getByRole("heading",{name:"Hello",exact:true}).waitFor();
    const styled=await frame.locator("#alpha-root > :first-child").evaluate(e=>{const s=getComputedStyle(e);return {padding:s.padding,fontSize:s.fontSize,gap:s.gap}});
    assert.deepEqual(styled,{padding:"24px",fontSize:"20px",gap:"12px"});
    await page.locator("#refine-input").fill("run shell command");
    await page.getByRole("button",{name:"Apply change",exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#refine-message").textContent.includes("Previous preview kept"));
    await frame.getByRole("heading",{name:"Hello",exact:true}).waitFor();
    await page.getByRole("button",{name:"Close preview",exact:true}).click();
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    // Project terminology is explicit, visible and portable; no global memory.
    await page.locator("#source").fill("canvas tone red");
    await page.locator("#project-tools summary").click();
    await page.locator("#term-name").fill("canvas tone");
    await page.locator("#term-target").selectOption("background");
    await page.getByRole("button",{name:"Add project term",exact:true}).click();
    assert.match(await page.locator("#source").inputValue(),/alias "canvas tone" means background/);
    const downloadPromise=page.waitForEvent("download");
    await page.getByRole("button",{name:"Save project file",exact:true}).click();
    const saved=JSON.parse(fs.readFileSync(await (await downloadPromise).path(),"utf8"));
    assert.equal(saved.version,1);assert.equal(saved.format,"prompt");
    await page.locator("#source").fill("heading Temporary");
    await page.locator("#project-file").setInputFiles({name:"alpha-project.json",mimeType:"application/json",buffer:Buffer.from(JSON.stringify(saved))});
    await page.waitForFunction(()=>document.querySelector("#project-message").textContent.includes("Project opened"));
    assert.equal(await page.locator("#source").inputValue(),saved.source);
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:25000});
    assert.equal(await frame.locator("#alpha-root > :first-child").evaluate(e=>getComputedStyle(e).backgroundColor),"rgb(255, 0, 0)");
    await page.locator("#refine-input").fill("canvas tone blue");
    await page.getByRole("button",{name:"Apply change",exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#refine-message").textContent.includes("Change applied and verified"));
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:25000});
    assert.equal(await frame.locator("#alpha-root > :first-child").evaluate(e=>getComputedStyle(e).backgroundColor),"rgb(0, 0, 255)");
    await page.getByRole("button",{name:"Close preview",exact:true}).click();
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    // Typed English composes real interactive elements without generating JS.
    await page.locator("#source").fill('Create page; heading Scoreboard; counter Score starting at 5; button "Plus" increments Score by 2; button "Reset" resets Score; text input Name; display submitted input Name; button "Submit" submits input Name');
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await frame.getByText("Score: 5",{exact:true}).waitFor();
    await frame.getByRole("button",{name:"Plus",exact:true}).click();
    await frame.getByText("Score: 7",{exact:true}).waitFor();
    await frame.getByRole("button",{name:"Plus",exact:true}).click();
    await frame.getByText("Score: 9",{exact:true}).waitFor();
    await frame.getByRole("button",{name:"Reset",exact:true}).click();
    await frame.getByText("Score: 5",{exact:true}).waitFor();
    await frame.getByRole("button",{name:"Submit",exact:true}).click();
    await frame.getByText("Enter Name",{exact:true}).waitFor();
    await frame.getByLabel("Name",{exact:true}).fill("Alex");
    await frame.getByRole("button",{name:"Submit",exact:true}).click();
    await frame.getByText("Submitted Name: Alex",{exact:true}).waitFor();
    await page.locator("#verification-summary").filter({hasText:"behavior"}).waitFor();
    await page.getByRole("button",{name:"Close preview",exact:true}).click();
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    await page.locator("#source").fill('Build a calculator with dark theme; title "Prompt calculator"');
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await frame.locator("[data-alpha-ready=true]").waitFor({timeout:25000});
    await frame.getByRole("heading",{name:"Prompt calculator"}).waitFor();
    await frame.getByLabel("a",{exact:true}).fill("8.5");await frame.getByLabel("b",{exact:true}).fill("2");
    await frame.getByLabel("operation",{exact:true}).selectOption("multiply");
    await frame.getByRole("button",{name:"Run",exact:true}).click();
    await frame.getByText("17",{exact:true}).waitFor();
    await page.getByRole("button",{name:"Close preview",exact:true}).click();
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    await page.locator("#source").fill('create page; heading "<script>alert(1)</script>"; paragraph "First then second"');
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await frame.getByRole("heading",{name:"<script>alert(1)</script>",exact:true}).waitFor();
    await frame.getByText("First then second",{exact:true}).waitFor();
    await page.getByRole("button",{name:"Close preview",exact:true}).click();
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    await page.locator("#source").fill('Create page; grid columns 2; card "Stock"; card "Sales"; table columns "Item|Qty" rows "Rice|3" and "Potato|2"; calculate total of 3 and 2; checkbox Done unchecked; when I press the button Plus, increase the count of points by two');
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await frame.getByRole("heading",{name:"Stock",exact:true}).waitFor();
    await frame.getByRole("heading",{name:"Sales",exact:true}).waitFor();
    await frame.getByRole("cell",{name:"Rice",exact:true}).waitFor();
    await frame.getByText("5",{exact:true}).waitFor();
    await frame.getByText("Done: Incomplete",{exact:true}).waitFor();
    await frame.getByRole("checkbox",{name:"Done",exact:true}).check();
    await frame.getByText("Done: Complete",{exact:true}).waitFor();
    await frame.getByRole("button",{name:"Plus",exact:true}).click();
    await frame.getByText("Points: 2",{exact:true}).waitFor();
    const grid=await frame.locator("#alpha-root > :first-child").evaluate(e=>({display:getComputedStyle(e).display,columns:getComputedStyle(e).gridTemplateColumns.split(" ").length,expected:innerWidth<600?1:2}));
    assert.equal(grid.display,"grid");assert.equal(grid.columns,grid.expected);
    await page.locator("#verification-summary").filter({hasText:"behavior"}).waitFor();
    await page.getByRole("button",{name:"Close preview",exact:true}).click();
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    await page.locator("#source").fill('Create page; navigation links Home and About; search box Find among Apple and Pineapple and Banana; timer Clock every second; contact form fields Name and Email');
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    // Alpha link nodes are internal route buttons, not external anchors.
    await frame.getByRole("button",{name:"About",exact:true}).waitFor();
    assert.equal(await frame.locator("#alpha-error").textContent(),"");
    await frame.getByLabel("Find",{exact:true}).fill("PINE");
    await frame.getByText("Pineapple",{exact:true}).waitFor();
    await frame.getByText("Apple",{exact:true}).waitFor({state:"detached"});
    await frame.getByRole("button",{name:"About",exact:true}).click();
    await frame.getByRole("heading",{name:"About",exact:true}).waitFor();
    assert.equal(await frame.getByLabel("Find",{exact:true}).inputValue(),"PINE");
    assert.equal(await frame.locator("#alpha-error").textContent(),"");
    await frame.getByRole("button",{name:"Home",exact:true}).click();
    await frame.getByRole("heading",{name:"Home",exact:true}).waitFor();
    assert.equal(await frame.getByLabel("Find",{exact:true}).inputValue(),"PINE");
    assert.equal(await frame.locator("#alpha-error").textContent(),"");
    await frame.getByText(/^Clock: [1-9][0-9]*$/).waitFor({timeout:10000});
    await frame.getByLabel("Name",{exact:true}).fill("Alex");
    await frame.getByLabel("Email",{exact:true}).fill("alex@example.test");
    await frame.getByRole("button",{name:"Submit",exact:true}).click();
    await frame.getByText("Submitted locally",{exact:true}).waitFor();
    assert.equal(await frame.locator("#alpha-error").textContent(),"");
    // Keep the old app open: the rejected build itself must remove it.
    assert.equal(await page.locator("#preview-shell iframe").count(),1);
    if(mobile)await page.getByRole("button",{name:"Code",exact:true}).click();
    await page.locator("#source").fill('create page; heading Hi then read file');
    await page.getByRole("button",{name:"Build app",exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#result-status").classList.contains("error"),null,{timeout:25000});
    assert.match(await page.locator("#result-status").innerText(),/unsupported|ambiguous/i);
    assert.equal(await page.locator("#preview-shell iframe").count(),0);
    assert.deepEqual(errors,[]);assert.deepEqual(external,[]);
    console.log(name,viewport.width,"exact prompt -> genuine Wasm preview; measured gap",gap,"calculator 17; no external requests");
  }finally{await context.close()}
}
(async()=>{
  try{
    await new Promise(resolve=>server.listen(0,"127.0.0.1",resolve));
    const origin="http://127.0.0.1:"+server.address().port;
    const b=await chromium.launch({headless:true,...(process.env.ALPHA_CHROMIUM_PATH?{executablePath:process.env.ALPHA_CHROMIUM_PATH,args:["--no-sandbox"]}:{})});
    try{await test(b,origin,{width:1440,height:900},false,"Chromium");await test(b,origin,{width:390,height:844},true,"Chromium");await test(b,origin,{width:320,height:640},true,"Chromium");}finally{await b.close()}
    if(process.env.ALPHA_TEST_WEBKIT==="1"){
      const b=await webkit.launch({headless:true});
      try{await test(b,origin,{width:1440,height:900},false,"WebKit");await test(b,origin,{width:390,height:844},true,"WebKit")}finally{await b.close()}
    }
  }finally{server.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
