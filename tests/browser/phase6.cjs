const assert=require("node:assert/strict");
const fs=require("node:fs"),path=require("node:path"),os=require("node:os");
const {spawn}=require("node:child_process");
const {chromium}=require("playwright");
(async()=>{
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),"alpha-preview-"));
 const source=path.join(dir,"app.alpha");
 const program=(title)=>`Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return {"kind":"heading","level":1,"text":"${title}"}\n`;
 fs.writeFileSync(source,program("Original preview"));
 const child=spawn(path.resolve(process.argv[2]),["preview",source,path.resolve(process.argv[3]),"127.0.0.1:0"],{stdio:["ignore","ignore","pipe"]});
 let browser;
 try{
   const addr=await new Promise((resolve,reject)=>{
     let data="";const timer=setTimeout(()=>reject(Error("preview start timeout")),10000);
     child.stderr.on("data",c=>{data+=c;const m=data.match(/listening on (127\.0\.0\.1:\d+)/);if(m){clearTimeout(timer);resolve(m[1]);}});
     child.on("exit",code=>{clearTimeout(timer);reject(Error("preview exited "+code+": "+data));});
   });
   browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
   const page=await browser.newPage();
   await page.goto("http://"+addr+"/");
   await page.getByRole("heading",{name:"Original preview"}).waitFor();
   fs.writeFileSync(source,program("Updated preview"));
   await page.getByRole("heading",{name:"Updated preview"}).waitFor();
   fs.writeFileSync(source,"not valid Alpha");
   await page.getByRole("heading",{name:"Alpha preview error"}).waitFor();
   fs.writeFileSync(source,program("Recovered preview"));
   await page.getByRole("heading",{name:"Recovered preview"}).waitFor();
   assert.equal(await page.getByRole("heading").innerText(),"Recovered preview");
   console.log("Phase 6 real browser local preview reload and syntax-error recovery PASS");
 }finally{if(browser)await browser.close();child.kill("SIGTERM");fs.rmSync(dir,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1});
