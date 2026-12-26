const assert=require("node:assert/strict");
const fs=require("node:fs"),path=require("node:path"),http=require("node:http");
const {chromium}=require("playwright");
(async()=>{
 const dir=path.resolve(process.argv[2]);
 const server=http.createServer((req,res)=>{
   const name=req.url.split("?")[0].split("/").pop();
   if(!["styled.html","gallery.html"].includes(name)){res.writeHead(404);return res.end();}
   res.setHeader("Content-Type","text/html; charset=utf-8");res.end(fs.readFileSync(path.join(dir,name)));
 });
 await new Promise(r=>server.listen(0,"127.0.0.1",r));
 let browser;
 try{
   browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
   const page=await browser.newPage({viewport:{width:390,height:844},reducedMotion:"reduce"});
   const failures=[];page.on("pageerror",e=>failures.push(e.message));
   const base="http://127.0.0.1:"+server.address().port;
   await page.goto(base+"/styled.html");
   await page.getByRole("heading",{name:"Tic-tac-toe"}).waitFor();
   const board=page.locator("#alpha-component-board");
   assert.equal(await board.evaluate(el=>getComputedStyle(el).display),"grid");
   assert.equal(await board.evaluate(el=>getComputedStyle(el).gridTemplateColumns.split(" ").length),3);
   assert.equal(await board.evaluate(el=>getComputedStyle(el).gap),"6px");
   assert.equal(await page.locator("#alpha-root > div").evaluate(el=>getComputedStyle(el).animationDuration),"0s");
   const first=page.getByRole("button",{name:"Cell 1",exact:true});
   await first.focus();await page.keyboard.press("Enter");
   assert.equal(await page.getByRole("button",{name:"Cell 1: X"}).innerText(),"X");
   assert.equal(await page.getByRole("button",{name:"Cell 5: O"}).innerText(),"O");
   await page.setViewportSize({width:1100,height:900});
   assert.equal(await board.evaluate(el=>getComputedStyle(el).gap),"10px");
   await page.goto(base+"/gallery.html");
   await page.getByRole("heading",{name:"UI gallery"}).waitFor();
   const root=page.locator("#alpha-root > div");
   assert.equal(await root.evaluate(el=>getComputedStyle(el).gridTemplateColumns.split(" ").length),2);
   await page.setViewportSize({width:390,height:844});
   assert.equal(await root.evaluate(el=>getComputedStyle(el).gridTemplateColumns.split(" ").length),1);
   assert.equal(await page.getByRole("listitem").count(),2);
   assert.equal(await page.getByRole("columnheader").count(),2);
   const image=page.getByRole("img",{name:"Teal color swatch"});
   assert.equal(await image.evaluate(async img=>{await img.decode();return img.naturalWidth;}),16);
   assert.equal(await page.locator("audio").getAttribute("controls"),"");
   const open=page.getByRole("button",{name:"Open details"});
   await open.click();await page.getByRole("dialog",{name:"Details"}).waitFor();
   await page.keyboard.press("Escape");
   await page.getByRole("dialog",{name:"Details"}).waitFor({state:"hidden"});
   assert.equal(await open.evaluate(el=>document.activeElement===el),true);
   await page.getByRole("link",{name:"Gallery route"}).click();
   assert.match(page.url(),/#gallery\?tab=media$/);
   await page.getByRole("button",{name:"Start timer"}).click();
   await page.getByRole("status").filter({hasText:"Ticks: 1"}).waitFor();
   await page.waitForTimeout(600);
   assert.equal(await page.getByRole("status").innerText(),"Ticks: 1");
   assert.deepEqual(failures,[]);
   console.log("Phase 3 browser: responsive grid, keyboard, reduced motion, semantic table/list, safe media, dialog focus, native link, timer PASS");
 }finally{
  if(browser)await browser.close();
  await new Promise(r=>server.close(r));
 }
})().catch(e=>{console.error(e);process.exitCode=1});
