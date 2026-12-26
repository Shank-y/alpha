const assert=require("node:assert/strict");
const fs=require("node:fs"),path=require("node:path");
const {spawn}=require("node:child_process");
const {chromium}=require("playwright");
(async()=>{
 const dir=path.resolve(process.argv[2]),bin=path.resolve(process.argv[3]);
 fs.mkdirSync(dir,{recursive:true});
 fs.writeFileSync(path.join(dir,"server.json"),JSON.stringify({client_html:"client.html",routes:[{method:"GET",path:"/api/stock",handler:"stock"}]}));
 const child=spawn(bin,["server","serve","core","examples/server/demo.alpha",path.join(dir,"server.json"),"127.0.0.1:0"],{stdio:["ignore","ignore","pipe"]});
 let browser;
 try{
  const addr=await new Promise((resolve,reject)=>{
    let data="";const timer=setTimeout(()=>reject(Error("Alpha server start timeout")),10000);
    child.stderr.on("data",c=>{data+=c;const m=data.match(/listening on (127\.0\.0\.1:\d+)/);if(m){clearTimeout(timer);resolve(m[1]);}});
    child.on("exit",code=>{clearTimeout(timer);reject(Error("Alpha server exited "+code+": "+data));});
  });
  browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
  const page=await browser.newPage();
  const requests=[];page.on("request",r=>requests.push(r.url()));
  await page.goto("http://"+addr+"/");
  await page.getByRole("heading",{name:"Alpha inventory client"}).waitFor();
  await page.getByRole("button",{name:"Load stock"}).click();
  await page.getByRole("status").filter({hasText:"Rice: 9007199254740993"}).waitFor();
  const calls=requests.length;
  await page.getByRole("button",{name:"Test ungranted endpoint"}).click();
  await page.getByRole("status").filter({hasText:"API unavailable"}).waitFor();
  assert.equal(requests.length,calls);
  assert.equal(requests.filter(u=>u.endsWith("/api/stock")).length,1);
  console.log("Phase 4 full-stack browser: Alpha source -> permissioned same-origin API -> Alpha server -> exact typed live result; ungranted endpoint blocked");
 }finally{
   if(browser)await browser.close();
   child.kill("SIGTERM");
 }
})().catch(e=>{console.error(e);process.exitCode=1;});
