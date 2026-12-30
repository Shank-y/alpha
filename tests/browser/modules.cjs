const {chromium}=require("playwright"),assert=require("node:assert/strict"),fs=require("node:fs"),os=require("node:os"),path=require("node:path"),{execFileSync}=require("node:child_process"),{pathToFileURL}=require("node:url");
const alpha=path.resolve(process.argv[2]||"target/debug/alpha");
const wasm=path.resolve(process.argv[3]||"target/wasm32-unknown-unknown/release/alpha_lang.wasm");
const dir=fs.mkdtempSync(path.join(os.tmpdir(),"alpha-ready-modules-"));
function run(...args){return execFileSync(alpha,args,{encoding:"utf8",stdio:"pipe"});}
function make(name,...options){const src=path.join(dir,name+".alpha"),html=path.join(dir,name+".html");run("module","create",name,src,...options);run("app","build","core",src,wasm,html);return pathToFileURL(html).href;}
async function until(fn){for(let i=0;i<80;i++){if(await fn())return;await new Promise(r=>setTimeout(r,100));}throw Error("timed out");}
(async()=>{
 let browser;
 try {
  const urls={
    calc:make("calculator","--title","Custom calculator","--theme","dark"),
    tabs:make("tabs"),
    modal:make("modal"),
    form:make("form-builder"),
    date:make("date-time-picker"),
    theme:make("theme"),
    game:make("tic-tac-toe"),
    timer:make("stopwatch"),
    rich:make("rich-text"),
    todo:make("todo-list"),
    cart:make("cart-app"),
    temp:make("temperature-converter")
  };
  const composition=path.join(dir,"composition.json");
  fs.writeFileSync(composition,JSON.stringify({title:"My composed page",modules:[{id:"calculator",config:{a:8,b:2,operation:"multiply"}},{id:"charts"},{id:"hero-section",config:{title:"My hero"}}]}));
  const src=path.join(dir,"composition.alpha"),html=path.join(dir,"composition.html");
  run("module","compose",composition,src);run("app","build","core",src,wasm,html);
  browser=await chromium.launch({headless:true,...(process.env.ALPHA_CHROMIUM_PATH?{executablePath:process.env.ALPHA_CHROMIUM_PATH,args:["--no-sandbox"]}:{})});
  const page=await browser.newPage({viewport:{width:390,height:844}});const errors=[];
  page.on("pageerror",e=>errors.push(e.message));
  const open=async url=>{await page.goto(url);await page.locator("[data-alpha-ready=true]").waitFor();};
  const button=n=>page.getByRole("button",{name:n,exact:true});
  const content=async t=>until(async()=>(await page.locator("main").innerText()).includes(t));
  await open(urls.calc);
  await content("Custom calculator");await page.getByLabel("a",{exact:true}).fill("8.5");await page.getByLabel("b",{exact:true}).fill("2");await page.getByLabel("operation",{exact:true}).selectOption("multiply");
  await button("Run").click();await content("17");
  await page.getByLabel("b",{exact:true}).fill("0");await page.getByLabel("operation",{exact:true}).selectOption("divide");await button("Run").click();await content("Check inputs");
  await page.getByLabel("b",{exact:true}).fill("..");await button("Run").click();await content("Check inputs");
  assert.equal(await page.locator("#alpha-error").innerText(),"");
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  await open(urls.tabs);await button("About").click();await content("About Alpha");
  await open(urls.modal);await button("Open dialog").click();assert.equal(await page.getByRole("dialog").isVisible(),true);await page.keyboard.press("Escape");assert.equal(await page.getByRole("dialog").isVisible(),false);
  await open(urls.form);await page.getByLabel("Name",{exact:true}).fill("Mira");await page.getByLabel("Email",{exact:true}).fill("mira@example.org");await button("Submit").click();await content("Submitted locally");
  await open(urls.date);await page.getByLabel("Date",{exact:true}).fill("2027-01-01");await content("2027-01-01");
  await open(urls.theme);await button("Switch theme").click();assert.equal(await page.locator("main > div").first().evaluate(el=>getComputedStyle(el).backgroundColor),"rgb(20, 43, 56)");
  await open(urls.game);await page.getByRole("button",{name:"Cell 1",exact:true}).click();await page.getByRole("button",{name:"Cell 1: X",exact:true}).waitFor();
  await open(urls.timer);await button("Start").click();await content("1 sec");await button("Pause").click();await content("1 sec");
  await open(urls.rich);await page.getByLabel("Text",{exact:true}).fill("Edited text");await button("Toggle bold").click();await content("Edited text");
  await open(urls.todo);await page.getByLabel("New task",{exact:true}).fill("Review Alpha");await button("Add task").click();await button("Review Alpha").click();await content("Done: Review Alpha");
  await open(urls.cart);await button("Add Notebook").click();await content("Total 20");await button("Add Notebook").click();await content("Total 40");
  await open(urls.temp);await content("32");
  await open(pathToFileURL(html).href);await content("My composed page");await content("16");await content("My hero");
  assert.deepEqual(errors,[]);
  console.log("Generated Alpha calculator, tabs, dialog, form, date, theme, tic-tac-toe, timer, editor, to-do, cart, temperature and composed chart UI passed.");
 }finally{if(browser)await browser.close();fs.rmSync(dir,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1});
