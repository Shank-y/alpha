const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const http = require("node:http");
const {execFileSync} = require("node:child_process");
const {chromium} = require("playwright");
const binary=path.resolve(process.argv[2]),wasm=path.resolve(process.argv[3]);
const root=fs.mkdtempSync(path.join(os.tmpdir(),"alpha-session-boundary-"));
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
async function until(test){for(let i=0;i<100;i++){if(await test())return;await delay(40)}throw Error("timed out")}
const source=`Program "Session isolation test"
Function APP_INIT returns Map
    Return {"login":"","user":"","read":false,"message":"Ready","private":""}
Function APP_UPDATE with state as Map,event as Map returns Map
    Choose event.action
        When "login"
            Set state.login to event.value
            Set state.private to ""
            Set state.message to "Signing in"
        When "logged"
            If event.value.status is 201
                Set state.user to state.login
                Set state.message to "Signed " plus state.user
            Else
                Set state.message to "Login failed"
            Set state.login to ""
        When "fetch"
            Set state.read to true
        When "clear"
            Set state.read to false
            Set state.private to ""
        When "received"
            Set state.read to false
            If event.value.status is 200
                Set state.private to event.value.body.value
            Else
                Set state.private to "Request failed"
    Return state
Function APP_VIEW with state as Map returns Map
    Let children is [{"kind":"heading","text":state.message},{"kind":"text","text":state.private},{"kind":"button","key":"old","label":"Login old","action":"login","payload":"old"},{"kind":"button","key":"new","label":"Login new","action":"login","payload":"new"},{"kind":"button","key":"fetch","label":"Fetch private","action":"fetch"},{"kind":"button","key":"clear","label":"Clear private","action":"clear"}]
    If state.login is not ""
        Set children to append(children,{"kind":"request","key":"shared-login","action":"logged","endpoint":"login","payload":{"user":state.login,"password":"fictional-password"}})
    If state.read
        Set children to append(children,{"kind":"request","key":"private","action":"received","endpoint":"private"})
    Return {"kind":"column","children":children}
`;
fs.writeFileSync(path.join(root,"app.alpha"),source);
fs.writeFileSync(path.join(root,"api.json"),JSON.stringify({endpoints:{login:{method:"POST",path:"/session/password",session:"password-login"},private:{method:"GET",path:"/api/private",session:"authenticated"}}}));
execFileSync(binary,["app","build","core",path.join(root,"app.alpha"),wasm,path.join(root,"index.html"),"--api",path.join(root,"api.json")]);
const tokens={old:"alpha_session_"+"a".repeat(64),new:"alpha_session_"+"b".repeat(64)};
let slowLogin=true,slowRead=false,heldLogin=null,heldRead=null;
const authSeen=[];
function json(res,status,value){if(res.destroyed)return;res.writeHead(status,{"Content-Type":"application/json"});res.end(JSON.stringify(value))}
const server=http.createServer(async(req,res)=>{
  if(req.url==="/"){res.writeHead(200,{"Content-Type":"text/html; charset=utf-8"});res.end(fs.readFileSync(path.join(root,"index.html")));return}
  if(req.url==="/session/password"){
    let body="";for await(const chunk of req)body+=chunk;
    const {user}=JSON.parse(body);
    const respond=()=>json(res,201,{token:tokens[user],expires_in:1000});
    if(user==="old"&&slowLogin){heldLogin=respond;return}respond();return;
  }
  if(req.url==="/api/private"){
    const user=Object.keys(tokens).find(k=>req.headers.authorization==="Bearer "+tokens[k]);
    authSeen.push(user);
    if(!user){json(res,401,{});return}
    const respond=()=>json(res,200,{value:user+" fictional private result"});
    if(user==="old"&&slowRead){heldRead=respond;return}respond();return;
  }
  res.writeHead(404);res.end();
});
(async()=>{
  let browser;
  try{
    await new Promise(resolve=>server.listen(0,"127.0.0.1",resolve));
    const origin="http://127.0.0.1:"+server.address().port;
    browser=await chromium.launch({headless:true,...(process.env.ALPHA_CHROMIUM_PATH?{executablePath:process.env.ALPHA_CHROMIUM_PATH,args:["--no-sandbox"]}:{})});
    const page=await browser.newPage();const errors=[];page.on("pageerror",e=>errors.push(e.message));
    const button=name=>page.getByRole("button",{name,exact:true});
    const hasText=async text=>(await page.locator("main").innerText()).includes(text);
    await page.goto(origin);await page.locator("[data-alpha-ready=true]").waitFor();
    // Reusing a request key with a changed credential must start the new request.
    await button("Login old").click();await until(()=>heldLogin!==null);
    await button("Login new").click();await until(()=>hasText("Signed new"));
    heldLogin();await delay(100);
    assert(await hasText("Signed new"));
    await button("Fetch private").click();await until(()=>hasText("new fictional private result"));
    assert.equal(authSeen.at(-1),"new");
    // A previous identity's delayed protected data cannot enter a new session.
    slowLogin=false;await button("Login old").click();await until(()=>hasText("Signed old"));
    slowRead=true;await button("Fetch private").click();await until(()=>heldRead!==null);
    await button("Login new").click();await until(()=>hasText("Signed new"));
    heldRead();await delay(150);
    assert(!await hasText("old fictional private result"));
    await button("Clear private").click();
    await button("Fetch private").click();await until(()=>hasText("new fictional private result"));
    assert.equal(authSeen.at(-1),"new");
    assert.deepEqual(errors,[]);
    console.log("Alpha session isolation: superseded login and stale protected response denied");
  }finally{if(browser)await browser.close();server.close();fs.rmSync(root,{recursive:true,force:true})}
})().catch(e=>{console.error(e);process.exitCode=1});
