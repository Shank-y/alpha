const assert=require("node:assert/strict"), fs=require("node:fs"),path=require("node:path"),http=require("node:http");
const {chromium}=require("playwright");
(async()=>{
 const dir=path.resolve(process.argv[2]), files=new Set(["arena.html","wireframe.html","platform.html","pwa/","pwa/index.html","pwa/sw.js","pwa/manifest.webmanifest","pwa/icon-192.png","pwa/icon-512.png"]);
 const server=http.createServer((req,res)=>{
   const name=req.url.slice(1);if(!files.has(name)){res.writeHead(404);return res.end();}
   const actual=name==="pwa/"?"pwa/index.html":name;
   res.setHeader("content-type",actual.endsWith(".js")?"application/javascript":actual.endsWith(".png")?"image/png":actual.endsWith(".webmanifest")?"application/manifest+json":"text/html; charset=utf-8");
   res.end(fs.readFileSync(path.join(dir,actual)));
 });
 await new Promise(r=>server.listen(0,"127.0.0.1",r));
 let browser;
 try{
  browser=await chromium.launch({headless:true,...(process.env.ALPHA_CHROMIUM?{executablePath:process.env.ALPHA_CHROMIUM}:{}),args:["--no-sandbox"]});
  const context=await browser.newContext({viewport:{width:390,height:844},hasTouch:true});
  const page=await context.newPage(),errors=[];page.on("pageerror",e=>errors.push(e.message));
  const base="http://127.0.0.1:"+server.address().port;
  const ready=()=>page.locator('[data-alpha-ready="true"]').waitFor();
  await page.goto(base+"/arena.html");await ready();
  assert.match(await page.locator("h1").innerText(),/Alpha arena/);
  const scene=page.locator("canvas");await scene.focus();await scene.press("ArrowRight");
  assert.equal(await page.getByText("Position: 32,20",{exact:true}).count(),1);
  assert.deepEqual(await scene.evaluate(c=>Array.from(c.getContext("2d").getImageData(1,1,1,1).data)),[15,33,53,255]);
  const bounds=await scene.boundingBox();await page.touchscreen.tap(bounds.x+bounds.width/2,bounds.y+bounds.height/2);
  assert.match(await page.getByText(/Position:/).innerText(),/Position: 1[45]\d,/);
  await page.getByRole("button",{name:"Start or pause"}).click();
  await page.waitForFunction(()=>Array.from(document.querySelectorAll('[role=status]')).some(e=>/^Frames: [1-9]/.test(e.textContent)));
  await page.getByRole("button",{name:"Start or pause"}).click();
  assert.equal(await page.locator("svg").count(),1);
  await page.goto(base+"/wireframe.html");await ready();await page.locator("canvas").focus();await page.locator("canvas").press("ArrowRight");
  assert.equal(await page.getByText("Yaw: 15",{exact:true}).count(),1);
  await page.goto(base+"/platform.html");await ready();
  await page.getByRole("button",{name:"Test camera"}).click();await page.getByText("Allowed: camera",{exact:true}).waitFor();
  await page.getByRole("button",{name:"Notify"}).click();await page.getByText("Denied: notice",{exact:true}).waitFor();
  const ssr=await browser.newContext({javaScriptEnabled:false});const plain=await ssr.newPage();await plain.goto(base+"/arena.html");
  assert.equal(await plain.getByRole("heading",{name:"Alpha arena"}).count(),1);
  assert.equal(await plain.getByRole("button",{name:"Start or pause"}).isDisabled(),true);await ssr.close();
  await page.goto(base+"/pwa/");await ready();
  await page.evaluate(()=>Promise.race([navigator.serviceWorker.ready,new Promise((_,reject)=>setTimeout(()=>reject(Error("service worker installation timed out")),10000))]));
  await page.reload();await ready();
  await page.waitForFunction(()=>!!navigator.serviceWorker.controller);
  await context.setOffline(true);await page.reload();await ready();
  await page.getByRole("button",{name:"Reset"}).click();
  assert.equal(await page.getByText("Position: 20,20",{exact:true}).count(),1);
  assert.deepEqual(errors,[]);
  assert.equal(JSON.parse(fs.readFileSync(path.join(dir,"desktop","platform.json"))).mode,"desktop");
  assert.equal(JSON.parse(fs.readFileSync(path.join(dir,"mobile","capacitor.config.json"))).webDir,"www");
  console.log("Phase 7 browser: 2D/3D scenes, touch/keys, chart, simulator denial, SSR hydration, PWA offline and platform packaging passed");
 }finally{if(browser)await browser.close();server.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
