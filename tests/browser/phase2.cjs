// Actual browser acceptance tests; application logic is authored in .alpha.
const assert=require("node:assert/strict");
const fs=require("node:fs");
const path=require("node:path");
const http=require("node:http");
const {chromium}=require("playwright");
async function main(){
 const dir=path.resolve(process.argv[2]);
 const server=http.createServer((req,res)=>{
   const name=req.url.split("?")[0].split("/").pop();
   if(!["game.html","notebook.html","calculator.html"].includes(name)){res.writeHead(404);return res.end();}
   res.setHeader("Content-Type","text/html; charset=utf-8");
   res.end(fs.readFileSync(path.join(dir,name)));
 });
 await new Promise(resolve=>server.listen(0,"127.0.0.1",resolve));
 let browser;
 try{
   browser=await chromium.launch({headless:true,args:["--no-sandbox"],...(process.env.ALPHA_CHROMIUM?{executablePath:process.env.ALPHA_CHROMIUM}:{})});
   const page=await browser.newPage({viewport:{width:390,height:844}});
   const failures=[];
   page.on("pageerror",e=>failures.push(e.message));
   const base="http://127.0.0.1:"+server.address().port;
   await page.goto(base+"/game.html");
   await page.getByRole("heading",{name:"Tic-tac-toe"}).waitFor();
   assert.equal(await page.locator("#alpha-root button").count(),10);
   await page.locator("#alpha-control-cell-0").click();
   assert.equal(await page.locator("#alpha-control-cell-0").innerText(),"X");
   assert.equal(await page.locator("#alpha-control-cell-4").innerText(),"O");
   assert.equal(await page.locator("#alpha-control-cell-0").isDisabled(),true);
   assert.equal(await page.locator("#alpha-control-cell-4").isDisabled(),true);
   await page.locator("#alpha-control-reset").click();
   assert.equal(await page.locator("#alpha-control-cell-0").innerText(),"Cell 1");
   assert.equal(await page.locator("#alpha-control-cell-4").isDisabled(),false);
   assert.deepEqual(await page.evaluate(()=>Object.keys(localStorage)),[]);
   await page.goto(base+"/notebook.html");
   await page.getByLabel("Note",{exact:true}).waitFor();
   await page.getByRole("button",{name:"Add note"}).click();
   assert.equal(await page.locator(".alpha-field-error").innerText(),"Enter a note");
   await page.getByLabel("Note",{exact:true}).fill("<script>unsafe</script> 🧪");
   await page.getByLabel("Complete").check();
   await page.getByLabel("Category").selectOption("work");
   await page.getByRole("button",{name:"Add note"}).click();
   assert.equal(await page.getByLabel("Note",{exact:true}).inputValue(),"");
   await page.getByRole("button",{name:"Increment"}).click();
   assert.equal(await page.getByRole("status").filter({hasText:/^[0-9]+$/}).innerText(),"9007199254740993");
   await page.getByRole("button",{name:"Notes",exact:true}).click();
   assert.equal(await page.locator(".alpha-text").innerText(),"<script>unsafe</script> 🧪 / work / TRUE");
   assert.equal(await page.locator("#alpha-root script").count(),0);
   assert.match(page.url(),/#notes$/);
   await page.goBack();
   await page.getByLabel("Note",{exact:true}).waitFor();
   await page.goForward();
   await page.locator(".alpha-text").waitFor();
   await page.reload();
   await page.locator(".alpha-text").waitFor();
   assert.equal(await page.locator(".alpha-text").innerText(),"<script>unsafe</script> 🧪 / work / TRUE");
   assert.equal(await page.getByRole("status").filter({hasText:/^[0-9]+$/}).innerText(),"9007199254740993");
   await page.goto(base+"/notebook.html#notes?tab=work");
   await page.reload();
   await page.locator(".alpha-text").waitFor();
   assert.match(page.url(),/#notes\?tab=work$/);
   assert.match(await page.evaluate(()=>Object.values(localStorage)[0]),/"route_params":\{"tab":"work"\}/);
   // Corrupted storage must fail closed and recover from APP_INIT, not crash.
   await page.getByRole("button",{name:"Home",exact:true}).click();
   await page.getByLabel("Note",{exact:true}).waitFor();
   await page.evaluate(()=>{for(const k of Object.keys(localStorage))localStorage.setItem(k,'{"bad":true}');});
   assert.deepEqual(await page.evaluate(()=>Object.values(localStorage)),['{"bad":true}']);
   await page.reload();
   await page.getByLabel("Note",{exact:true}).waitFor();
   assert.equal(await page.getByRole("status").filter({hasText:/^[0-9]+$/}).innerText(),"9007199254740992");
   assert.equal(await page.locator("#alpha-error").innerText(),"");
   await page.goto(base+"/calculator.html");
   await page.getByLabel("Bill",{exact:true}).fill("200");
   await page.getByRole("button",{name:"Calculate"}).click();
   assert.equal(await page.getByLabel("Total",{exact:true}).inputValue(),"230");
   assert.equal(await page.getByLabel("Total",{exact:true}).getAttribute("readonly"),"");
   assert.deepEqual(failures,[]);
   console.log("Browser acceptance: game moves/restart, form/validation, routing/history, exact integer, persistence, XSS-safe rendering, corrupt-state recovery PASS");
 } finally {
   if(browser)await browser.close();
   await new Promise(resolve=>server.close(resolve));
 }
}
main().catch(e=>{console.error(e);process.exitCode=1;});
