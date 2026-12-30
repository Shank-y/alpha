const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium,webkit} = require('playwright');
const origin='https://alpha-studio-beta-c93zab0s1-none-dbe5.vercel.app';
const expected='aab29d2c5db8ca735cbbcd0dbde1c33950cce3be';
async function check(){
 const res=await fetch(origin+'/build-info.json');assert.equal(res.status,200);
 const info=await res.json();assert.equal(info.commit,expected);assert.equal(info.toolchain,'1.89.0');assert.equal(info.max_wasm_memory_bytes,134217728);
 for(const [name,meta] of Object.entries(info.files)){
  const r=await fetch(origin+'/'+name);assert.equal(r.status,200);
  const bytes=Buffer.from(await r.arrayBuffer());assert.equal(bytes.length,meta.bytes);
  assert.equal(crypto.createHash('sha256').update(bytes).digest('hex'),meta.sha256);
  if(name.endsWith('.wasm')) assert.match(r.headers.get('content-type'),/application\/wasm/);
 }
 const tmp=await fs.mkdtemp(path.join(os.tmpdir(),'alpha-live-'));
 try{
 for(const [engine,type,views] of [['chromium',chromium,[{width:1440,height:900},{width:390,height:844},{width:320,height:640}]],['webkit',webkit,[{width:390,height:844}]]]){
 const browser=await type.launch({headless:true});
 try{for(const viewport of views){
 const mobile=viewport.width<=700;
 const context=await browser.newContext({viewport,hasTouch:mobile,isMobile:mobile,acceptDownloads:true});
 try{
 const page=await context.newPage(),errors=[],external=[];
 page.on('pageerror',err=>errors.push(err.message));
 page.on('request',r=>{if(/^https?:/.test(r.url())&&!r.url().startsWith(origin+'/'))external.push(r.url())});
 const btn=name=>page.getByRole('button',{name,exact:true});
 await page.goto(origin);await page.waitForFunction(()=>document.querySelector('#runtime-status')?.innerText.includes('ready'),null,{timeout:25000});
 await page.locator('#format').selectOption('core');await page.locator('#source').fill('Program "Welcome to Alpha"\nShow "Hello, Alpha!"\nShow sum([2, 3, 5])');
 await btn('Run program').click();await page.waitForFunction(()=>document.querySelector('#output').innerText.includes('Hello, Alpha!'));assert.match(await page.locator('#output').innerText(),/10/);
 if(mobile)await btn('Code').click();await page.locator('#example').selectOption('math');await page.locator('#inputs').fill('21');
 await btn('Run program').click();await page.waitForFunction(()=>document.querySelector('#output').innerText.includes('42'));
 if(mobile)await btn('Modules').click();
 await page.locator('#module-search').fill('calculator');await page.getByRole('button',{name:'Basic calculator logic',exact:true}).click();
 await page.waitForFunction(()=>document.querySelector('#module-id').innerText.includes('MODULE.CALCULATOR'));
 await page.locator('#module-name').fill('Newcomer calculator');await page.locator('#theme').selectOption('dark');
 await btn('Generate into editor').click();await page.waitForFunction(()=>document.querySelector('#source').value.includes('Newcomer calculator'));
 await btn('Build & preview').click();const iframe=page.locator('#preview-shell iframe');await iframe.waitFor({timeout:25000});
 assert.equal(await iframe.getAttribute('sandbox'),'allow-scripts allow-forms');
 const frame=page.frameLocator('#preview-shell iframe');await frame.locator('[data-alpha-ready=true]').waitFor({timeout:25000});
 await frame.getByRole('heading',{name:'Newcomer calculator'}).waitFor();
 await frame.getByLabel('a',{exact:true}).fill('8.5');await frame.getByLabel('b',{exact:true}).fill('2');await frame.getByLabel('operation',{exact:true}).selectOption('multiply');
 await frame.getByRole('button',{name:'Run',exact:true}).click();await frame.getByText('17',{exact:true}).waitFor();
 const download=page.waitForEvent('download');await btn('Download HTML').click();const file=await download;assert.equal(file.suggestedFilename(),'alpha-app.html');
 const out=path.join(tmp,engine+'-'+viewport.width+'.html');await file.saveAs(out);
 const exported=await context.newPage();await exported.goto(pathToFileURL(out).href);await exported.locator('[data-alpha-ready=true]').waitFor({timeout:25000});
 await exported.getByLabel('a',{exact:true}).fill('8.5');await exported.getByLabel('b',{exact:true}).fill('2');await exported.getByLabel('operation',{exact:true}).selectOption('multiply');await exported.getByRole('button',{name:'Run',exact:true}).click();await exported.getByText('17',{exact:true}).waitFor();
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>window.innerWidth),false);assert.deepEqual(errors,[]);assert.deepEqual(external,[]);
 console.log(engine+' '+viewport.width+'x'+viewport.height+': public compiler, module, calculation, exported app passed');
 }finally{await context.close();}
 }}finally{await browser.close();}
 }
 }finally{await fs.rm(tmp,{recursive:true,force:true});}
}
check().catch(e=>{console.error(e);process.exitCode=1});
