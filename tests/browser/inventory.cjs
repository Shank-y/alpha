const {chromium}=require("playwright");
const assert=require("node:assert/strict");
const fs=require("node:fs");
const os=require("node:os");
const path=require("node:path");
const {spawn,execFileSync}=require("node:child_process");
const alpha=path.resolve(process.argv[2]||"target/debug/alpha");
const wasm=path.resolve(process.argv[3]||"target/wasm32-unknown-unknown/release/alpha_lang.wasm");
const demo=path.resolve("examples/inventory-app");
const dir=fs.mkdtempSync(path.join(os.tmpdir(),"alpha-stockroom-"));
const manager="demo_manager_fictional_key_123456789";
const viewer="demo_viewer_fictional_key_123456789";
const origin="http://127.0.0.1:18765";
function run(...args){return execFileSync(alpha,args,{stdio:"pipe",encoding:"utf8"});}
function hash(password){return execFileSync(alpha,["server","hash-password"],{input:password,encoding:"utf8"}).trim();}
async function api(method,p,token,body){
 const headers={};if(token)headers.Authorization="Bearer "+token;
 if(body!==undefined)headers["Content-Type"]="application/json";
 const r=await fetch(origin+p,{method,headers,body:body===undefined?undefined:JSON.stringify(body)});
 return [r.status,await r.json()];
}
async function until(fn,timeout=20000){
 const end=Date.now()+timeout;let last;
 while(Date.now()<end){try{if(await fn())return;}catch(e){last=e}await new Promise(r=>setTimeout(r,100))}
 throw new Error("Timed out"+(last?": "+last.message:""));
}
(async()=>{
 let child,browser;
 try {
  for(const f of ["host.json","server.json"])fs.copyFileSync(path.join(demo,f),path.join(dir,f));
  fs.writeFileSync(path.join(dir,"inventory.sqlite"),"");
  fs.writeFileSync(path.join(dir,"sessions.sqlite"),"");
  run("database","migrate",path.join(dir,"host.json"),"inventory-v1");
  run("run",path.join(demo,"seed.alpha"),"--host-policy",path.join(dir,"host.json"));
  run("app","build","core",path.join(demo,"client.alpha"),wasm,path.join(dir,"inventory.html"),"--api",path.join(demo,"client.api.json"));
  // Persistent state may never be enabled on authenticated bundles.
  assert.throws(()=>run("app","build","core",path.join(demo,"client.alpha"),wasm,path.join(dir,"bad.html"),"--api",path.join(demo,"client.api.json"),"--storage"));
  const managerHash=hash(manager),viewerHash=hash(viewer);
  const start=()=>spawn(alpha,["server","serve","core",path.join(demo,"server.alpha"),path.join(dir,"server.json"),"127.0.0.1:18765"],{env:{...process.env,ALPHA_INVENTORY_MANAGER_HASH:managerHash,ALPHA_INVENTORY_VIEWER_HASH:viewerHash},stdio:"inherit"});
  child=start();
  await until(async()=> (await fetch(origin+"/health")).ok);
  assert.equal((await api("GET","/api/dashboard"))[0],401);
  const [loginCode,session]=await api("POST","/session/password",null,{user:"observer",password:viewer});assert.equal(loginCode,201);const observer=session.token;
  assert.equal((await api("POST","/api/products",observer,{sku:"FORBIDDEN",name:"Not allowed",reorder:1}))[0],403);
  assert.equal((await api("POST","/api/movements",observer,{ref:"bad",sku:"NB-101",delta:1}))[0],403);
  assert.equal((await api("POST","/api/report",observer,{}))[0],403);
  // Password does not work as a bearer. Session survives restart but revocation is durable.
  assert.equal((await api("GET","/api/dashboard",viewer))[0],401);
  assert.equal((await api("GET","/api/dashboard",observer))[0],200);
  await new Promise(resolve=>{child.once("exit",resolve);child.kill()});
  child=start();await until(async()=> (await fetch(origin+"/health")).ok);
  assert.equal((await api("GET","/api/dashboard",observer))[0],200);
  assert.equal((await api("DELETE","/session",observer))[0],200);
  assert.equal((await api("GET","/api/dashboard",observer))[0],401);
  // Expire a fictional test session in the isolated test DB (no wall-clock sleep).
  const [,expiring]=await api("POST","/session/password",null,{user:"observer",password:viewer});
  execFileSync("python3",["-c","import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('UPDATE alpha_sessions_v1 SET expires=0'); c.commit()",path.join(dir,"sessions.sqlite")]);
  assert.equal((await api("GET","/api/dashboard",expiring.token))[0],401);
  browser=await chromium.launch({headless:true,...(process.env.ALPHA_CHROMIUM_PATH?{executablePath:process.env.ALPHA_CHROMIUM_PATH,args:["--no-sandbox"]}:{})});
  const page=await browser.newPage({viewport:{width:390,height:844},acceptDownloads:true});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  const button=(name)=>page.getByRole("button",{name,exact:true});
  const fill=(label,value)=>page.getByLabel(label,{exact:true}).fill(value);
  const expectText=async(t)=>until(async()=>(await page.locator("main").innerText()).includes(t));
  await page.goto(origin);await page.locator("[data-alpha-ready=true]").waitFor();
  await fill("Password","wrong_fake_password_at_least_32_chars");await button("Sign in").click();await expectText("Not signed in");
  await fill("Password",manager);await button("Sign in").click();await expectText("Field notebook");await expectText("Signed in: manager");
  assert.equal(await page.evaluate(()=>localStorage.length),0);
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  await button("Products").click();await fill("SKU","DEMO-TEST");await fill("Product name","Test sample");await fill("Reorder threshold","4");
  await button("Add product").click();await expectText("Product added.");await expectText("Test sample");
  await page.locator("#alpha-control-edit-DEMO-TEST").click();
  await fill("Product name","Test sample updated");await button("Save product").click();await expectText("Product updated.");await expectText("Test sample updated");
  await page.getByLabel("Product",{exact:true}).selectOption("DEMO-TEST");await fill("Quantity","12");await fill("Unique movement reference","BROWSER-IN");
  await button("Record movement").click();await expectText("Stock movement recorded.");
  await page.getByLabel("Direction",{exact:true}).selectOption("out");await fill("Quantity","15");await fill("Unique movement reference","TOO-MUCH");await button("Record movement").click();await expectText("Request rejected");
  await fill("Quantity","3");await fill("Unique movement reference","BROWSER-OUT");await button("Record movement").click();await expectText("Stock movement recorded.");
  await page.getByLabel("Direction",{exact:true}).selectOption("in");await fill("Quantity","12");await fill("Unique movement reference","BROWSER-IN");await button("Record movement").click();await expectText("Request rejected");
  await button("Activity").click();await expectText("BROWSER-OUT");await expectText("BROWSER-IN");
  assert.equal((await page.locator("main").innerText()).includes("TOO-MUCH"),false);
  await button("Reports").click();
  for (const [label,name] of [["Download Excel","stock-report.xlsx"],["Download PDF","stock-report.pdf"],["Download CSV","stock-report.csv"],["Download Excel","stock-report.xlsx"]]) {
    const promised=page.waitForEvent("download");
    await button(label).click();const file=await promised;assert.equal(file.suggestedFilename(),name);
    await file.saveAs(path.join(dir,name));await expectText("Downloaded "+name);
  }
  assert(fs.statSync(path.join(dir,"stock-report.xlsx")).size>1000);
  assert(fs.readFileSync(path.join(dir,"stock-report.pdf"),"utf8").startsWith("%PDF-1.4"));
  assert(fs.readFileSync(path.join(dir,"stock-report.csv"),"utf8").includes("DEMO-TEST,Test sample updated,9,4,Healthy"));
  execFileSync("python3",["-c","import zipfile,sys,xml.etree.ElementTree as E; z=zipfile.ZipFile(sys.argv[1]); n={'x':'http://schemas.openxmlformats.org/spreadsheetml/2006/main'}; ns='{'+n['x']+'}'; strings=[''.join(t.itertext()) for t in E.fromstring(z.read('xl/sharedStrings.xml')).findall('x:si',n)]; rows=[]; root=E.fromstring(z.read('xl/worksheets/sheet1.xml'));\nfor row in root.findall('.//x:row',n):\n vals=[strings[int(c.find('x:v',n).text)] if c.get('t')=='s' else c.find('x:v',n).text for c in row.findall('x:c',n)]; rows.append(vals)\nassert ['DEMO-TEST','Test sample updated','9','4','Healthy'] in rows,rows",path.join(dir,"stock-report.xlsx")]);
  if(process.env.ALPHA_INVENTORY_SCREENSHOT){await button("Overview").click();await page.screenshot({path:process.env.ALPHA_INVENTORY_SCREENSHOT,fullPage:true})}
  await button("Sign out").click();await expectText("Welcome back");
  await fill("Username","observer");await fill("Password",viewer);await button("Sign in").click();await expectText("Signed in: observer");await expectText("Test sample");
  await button("Products").click();assert.equal(await button("Add product").count(),0);
  await button("Reports").click();assert.equal(await button("Download Excel").isDisabled(),true);
  await page.setViewportSize({width:1280,height:900});assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  await page.reload();await expectText("Welcome back");await fill("Password",manager);await button("Sign in").click();await expectText("Test sample");await expectText("9 units");
  assert.deepEqual(errors,[]);assert.equal(await page.locator("#alpha-error").innerText(),"");
  console.log("Alpha inventory: end-to-end manager/observer, denied access, stock rollback, duplicate reference, SQLite persistence, real XLSX/PDF/CSV downloads, mobile and desktop passed");
 } finally {if(browser)await browser.close();if(child)child.kill();fs.rmSync(dir,{recursive:true,force:true})}
})().catch(e=>{console.error(e);process.exitCode=1});
