"use strict";
const $=id=>document.getElementById(id);
const examples={hello:'Program "Hello"\nShow "Hello, Alpha!"',
  math:'Show integer(input()) times 2',
  'prompt-page':'create A page\nheading\nalpha works\nthan space 4 cm\nthan alpha is good sub heading',
  'prompt-calculator':'Build a calculator with dark theme; title "My calculator"',
  factorial:'Function factorial with n\n    If n below 2 return 1\n    Return n times factorial(n - 1)\nShow factorial(6)'};
let worker=null, ready=null, seq=0, pending=new Map(), busy=0, module=null, selectedAddress=null, exported=null, editBase=null;
let startupTimer=null,startupReject=null;
const smallScreen=window.matchMedia("(max-width:700px)");
const panelIds=["work-panel","library-panel","output-panel"];
const panelHeadings={"work-panel":"work-heading","library-panel":"library-heading","output-panel":"output-heading"};
let activePanel="work-panel";
function syncPanels(){
  $("mobile-nav").hidden=!smallScreen.matches;
  for(const id of panelIds)$(id).hidden=smallScreen.matches&&id!==activePanel;
  for(const button of $("mobile-nav").querySelectorAll("button"))
    button.setAttribute("aria-pressed",String(button.dataset.panel===activePanel));
}
function mobilePanel(id,focus=false){
  if(!smallScreen.matches||!panelIds.includes(id))return;
  activePanel=id;syncPanels();
  if(focus)$(panelHeadings[id]).focus({preventScroll:true});
  window.scrollTo(0,0);
}
for(const button of $("mobile-nav").querySelectorAll("button"))
  button.addEventListener("click",()=>mobilePanel(button.dataset.panel));
smallScreen.addEventListener("change",syncPanels);syncPanels();

function runtimeStatus(text,kind=""){$("runtime-status").textContent=text;$("lamp").className="status-lamp "+kind}
function clearWorker(reason){
  if(worker)worker.terminate();worker=null;ready=null;clearTimeout(startupTimer);
  for(const {reject,timer} of pending.values()){clearTimeout(timer);reject(Error(reason))}
  pending.clear();if(startupReject){const reject=startupReject;startupReject=null;reject(Error(reason))}runtimeStatus(reason,"failed");
}
function ensureWorker(){
  if(ready)return ready;
  worker=new Worker("worker.js");
  const active=worker;
  runtimeStatus("Starting local compiler…");
  ready=new Promise((resolve,reject)=>{
    startupReject=reject;
    startupTimer=setTimeout(()=>{if(worker===active){clearWorker("Compiler startup timed out");reject(Error("Compiler startup timed out"))}},15000);
    active.onmessage=e=>{
      if(worker!==active)return;
      const m=e.data;
      if(m.type==="ready"){clearTimeout(startupTimer);startupReject=null;runtimeStatus("Local compiler ready","ready");resolve();return}
      if(m.type==="fatal"){const reason=m.message||"Runtime stopped";clearWorker(reason);reject(Error(reason));return}
      const call=pending.get(m.id);
      if(m.type==="result"&&call){pending.delete(m.id);clearTimeout(call.timer);call.resolve(m.reply)}
    };
    active.onerror=e=>{if(worker===active){const message=e.message||"Worker unavailable";clearWorker(message);reject(Error(message))}};
  });
  return ready;
}
async function request(payload){
  await ensureWorker();
  const active=worker,id=++seq;
  if(!active)throw Error("Compiler stopped");
  return new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>{if(worker===active)clearWorker("Execution timed out. Start again.")},8000);
    pending.set(id,{resolve,reject,timer});
    active.postMessage({id,request:payload});
  });
}
function setBusy(delta){
  busy+=delta;const locked=busy>0;
  $("stop").disabled=!locked;$("mobile-stop").disabled=!locked;
  for(const id of ["run","validate","convert","preview","mobile-preview","format","example","theme","module-search","add-term","save-project","open-project","term-target"])$(id).disabled=locked;
  $("term-name").readOnly=locked;
  for(const id of ["source","inputs","module-config","module-name"])$(id).readOnly=locked;
  $("module-app").disabled=locked||module?.kind==="host"||module?.kind==="bundle";
  for(const b of $("module-results").children)b.disabled=locked;
  $("refine-submit").disabled=locked||!editBase;
  $("refine-input").readOnly=locked;
  for(const b of $("refine-choices").children)b.disabled=locked;
  $("generate").disabled=locked||!module||module.kind==="bundle";
}
function status(message,error=false){$("result-status").textContent=message;$("result-status").className="result-status"+(error?" error":"")}
function showError(e){status(String(e.message||e),true)}
function result(reply){if(!reply.ok){const d=reply.diagnostic||{};throw Error("Line "+(d.line??1)+": "+(d.message||"Request rejected"))}return reply.result}
function editorPayload(action){return {action,format:$("format").value,source:$("source").value}}
function formatChanged(){
  const prompt=$("format").value==="prompt";
  $("run").textContent=prompt?"Build app":"Run program";
  $("convert").textContent=prompt?"Generate Alpha source":"Convert format";
  $("inputs").disabled=prompt;
  $("terminology-form").hidden=!prompt;
  $("editor-help").textContent=prompt?"Describe a page, heading, spacing, theme or known module. This deterministic compiler handles supported wording offline; quote exact text.":"Choose Natural instructions for prompt-like pages and modules, or write structured Alpha. Nothing is sent to an AI service.";
}
$("format").addEventListener("change",()=>{formatChanged();invalidateRefinement()});formatChanged();
function updateSize(){const s=$("source").value;$("source-size").textContent=s.split("\n").length+" lines · "+new TextEncoder().encode(s).length+" bytes"}
function setSource(source,format,keepExample=false){
  $("source").value=source;$("format").value=format;formatChanged();if(!keepExample)$("example").value="";
  updateSize();$("output").textContent="";$("steps").textContent="– steps";$("inputs-used").textContent="– inputs";
  status("Source updated. Validate or run it.");$("editor-message").textContent="Source updated. Validate or run it.";
  if(exported){closePreview();$("preview-state").textContent="Source changed. Build a fresh preview."}
}
function download(name,body,type){const u=URL.createObjectURL(new Blob([body],{type}));const a=document.createElement("a");a.href=u;a.download=name;document.body.append(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(u),3000)}
async function execute(action){
  if(action==="run"&&$("format").value==="prompt"){await buildPreview();return;}
  setBusy(1);status(action==="run"?"Running in local worker…":action==="validate"?"Validating…":"Converting…");$("output").textContent="";$("steps").textContent="– steps";$("inputs-used").textContent="– inputs";
  if(action!=="convert")mobilePanel("output-panel",true);
  try{
    const payload=editorPayload(action);
    if(action==="run")payload.inputs=$("inputs").value?$("inputs").value.split(/\r?\n/):[];
    const r=result(await request(payload));
    if(action==="run"){$("output").textContent=(r.output||"(No printed output)")+(r.return!=="NOTHING"?"\nReturn: "+r.return:"");$("steps").textContent=r.steps+" steps";$("inputs-used").textContent=r.inputs_consumed+" inputs";status("Execution complete");}
    if(action==="validate"){$("output").textContent="Valid Alpha program.\n"+r.functions+" functions · "+r.instructions+" main instructions";status("Validation passed; not executed")}
    if(action==="convert"){setSource(r.source,r.format);const note=payload.format==="prompt"?"Generated checked Alpha source from your natural instructions.":"Converted using Alpha's semantic model.";$("output").textContent=note;status("Conversion complete");$("editor-message").textContent=note}
  }catch(e){showError(e);mobilePanel("output-panel",true)}finally{setBusy(-1)}
}
$("source").addEventListener("input",()=>{invalidateRefinement();updateSize();$("example").value="";$("editor-message").textContent="";if(exported)$("preview-state").textContent="Editor changed. Rebuild to preview this version.";if($("output").textContent)status("Editor changed. Run again for current output.")});updateSize();
$("example").addEventListener("change",()=>{const s=examples[$("example").value];if(s)setSource(s,$("example").value.startsWith("prompt-")?"prompt":"core",true)});
for(const [id,action] of [["run","run"],["validate","validate"],["convert","convert"]])$(id).addEventListener("click",()=>execute(action));
for(const id of ["stop","mobile-stop"])$(id).addEventListener("click",()=>clearWorker("Stopped. Run again to restart."));
$("save-source").addEventListener("click",()=>download($("format").value==="core"?"program.alpha":$("format").value==="prompt"?"program.alpha-prompt.txt":"program.alm",$("source").value,"text/plain;charset=utf-8"));
$("add-term").addEventListener("click",()=>{
  const term=$("term-name").value.trim().replace(/ +/g," "),target=$("term-target").value;
  if(!/^[a-zA-Z-]+(?: [a-zA-Z-]+){0,3}$/.test(term)||term.length>48||!target){
    $("project-message").textContent="Use a distinct term of one to four words and choose a meaning.";return;
  }
  // This is visible, editable source, not hidden behavior learning.
  setSource("alias "+JSON.stringify(term)+" means "+target+"\n"+$("source").value,"prompt");
  $("project-message").textContent="Term added to the project instructions. Build or validate to check it.";
  $("term-name").value="";
});
$("save-project").addEventListener("click",()=>{
  const data={version:1,format:$("format").value,source:$("source").value};
  download("alpha-project.json",JSON.stringify(data,null,2),"application/json");
  $("project-message").textContent="Project instructions and explicit terms saved as a local file.";
});
$("open-project").addEventListener("click",()=>$("project-file").click());
$("project-file").addEventListener("change",async()=>{
  const file=$("project-file").files[0];$("project-file").value="";
  if(!file||busy)return;
  try{
    if(file.size>1_048_576)throw Error("Project file exceeds 1 MiB");
    const data=JSON.parse(await file.text());
    if(busy)throw Error("Wait until the current operation finishes");
    if(!data||typeof data!=="object"||Array.isArray(data)||data.version!==1||!["prompt","core","model"].includes(data.format)||typeof data.source!=="string"||new TextEncoder().encode(data.source).length>262144||Object.keys(data).some(k=>!["version","format","source"].includes(k)))throw Error("Invalid Alpha project file");
    setSource(data.source,data.format);
    $("project-message").textContent="Project opened locally. Build or validate when ready.";
  }catch(e){$("project-message").textContent=String(e.message||e)}
});

function invalidateRefinement(){
  editBase=null;$("refinement-panel").hidden=true;$("refine-submit").disabled=true;
  $("refine-choices").replaceChildren();$("refine-message").textContent="";
}
function closePreview(){
  exported=null;invalidateRefinement();$("verification-report").hidden=true;
  $("verification-list").replaceChildren();
  $("preview-shell").replaceChildren();
  const p=document.createElement("p");p.textContent="No preview running."; $("preview-shell").append(p);
  $("clear-preview").disabled=true;$("download-app").disabled=true;
}
$("clear-preview").addEventListener("click",closePreview);
$("download-app").addEventListener("click",()=>{if(exported)download("alpha-app.html",exported,"text/html;charset=utf-8")});
function renderExport(data, source){
  closePreview();exported=data.html;
  const frame=document.createElement("iframe");frame.title="Alpha interactive app preview";
  frame.setAttribute("sandbox",data.local_downloads?"allow-scripts allow-forms allow-downloads":"allow-scripts allow-forms");frame.referrerPolicy="no-referrer";frame.srcdoc=data.html;
  $("preview-shell").replaceChildren(frame);$("clear-preview").disabled=false;$("download-app").disabled=false;
  $("preview-state").textContent=data.local_downloads?"Isolated preview. Explicit local CSV download only; no storage or API grants.":"Isolated preview. No storage or API grants; close or download the generated app.";
  if(data.generated_source){
    $("output").textContent=data.generated_source;status("Prompt compiled; app preview ready");
    if(data.verification){
      const report=data.verification;
      $("verification-summary").textContent=report.status==="verified"?
        "Intent verified · "+report.count+" checks"+(report.behavior_count?" ("+report.behavior_count+" behavior)":""):"Validated · "+report.scope;
      for(const check of report.checks||[]){
        const row=document.createElement("li");row.textContent=check.requirement+" — "+JSON.stringify(check.observed);$("verification-list").append(row);
      }
      $("verification-report").hidden=false;
    }
    if(data.editable){
      editBase=source;
      $("refinement-panel").hidden=false;$("refine-input").value="";
      $("refine-submit").disabled=busy>0;
      $("refine-message").textContent=data.interactive?"Refinement rebuilds the page and resets its running values.":"";
    }
  }else if(!$("output").textContent)status("App preview ready");
}
async function buildPreview(){
  closePreview();setBusy(1);$("output").textContent="";status("Building app…");$("preview-state").textContent="Building actual Alpha/Wasm app…";mobilePanel("output-panel",true);
  const payload=editorPayload("app_export");
  try{
    const data=result(await request(payload));renderExport(data,payload.source);
    if(smallScreen.matches&&activePanel==="output-panel"){$("preview-heading").focus({preventScroll:true});$("preview-heading").scrollIntoView({block:"start"})}
  }catch(e){$("preview-state").textContent=String(e.message||e);showError(e)}finally{setBusy(-1)}
}
async function refinePage(instruction){
  if(!editBase||busy||!instruction.trim())return;
  const base=editBase;setBusy(1);
  $("refine-message").textContent="Resolving your change…";$("refine-choices").replaceChildren();
  try{
    const data=result(await request({action:"app_refine",previous:base,instruction}));
    if(data.status==="clarify"){
      $("refine-message").textContent=data.question;
      for(const option of data.choices){
        const button=document.createElement("button");button.type="button";button.textContent=option.label;
        button.addEventListener("click",()=>refinePage(option.instruction));$("refine-choices").append(button);
      }
      // Keep the free-text field available for anything outside the options.
    }else if(data.status==="ready"){
      setSource(data.resolved_prompt,"prompt");renderExport(data,data.resolved_prompt);
      $("refine-message").textContent="Change applied and verified. Other page instructions preserved."+(data.interactive?" Running values reset.":"");
    }else throw Error("Unknown refinement response");
  }catch(e){$("refine-message").textContent=String(e.message||e)+" Previous preview kept."}
  finally{setBusy(-1)}
}
$("refine-submit").addEventListener("click",()=>refinePage($("refine-input").value));
$("refine-input").addEventListener("input",()=>{$("refine-choices").replaceChildren();$("refine-message").textContent=""});
for(const id of ["preview","mobile-preview"])$(id).addEventListener("click",buildPreview);
let searchGen=0,searchTimer=null;
async function searchModules(){
  const generation=++searchGen;
  try{
    const q=$("module-search").value.trim();
    let data=result(await request({action:"module_search",query:q}));
    if(!data.matched&&q.includes(" "))data=result(await request({action:"module_search",query:q.replace(/\s+/g,"-")}));
    if(generation!==searchGen)return;
    $("module-count").textContent=data.matched+" matches · "+data.total+" modules";
    $("module-results").replaceChildren();
    for(const m of data.modules){
      const b=document.createElement("button");b.type="button";b.className="module-row";b.disabled=busy>0;b.setAttribute("aria-pressed",String(module?.id===m.id));
      const title=document.createElement("span");title.textContent=m.title;const kind=document.createElement("span");kind.className="kind";kind.textContent=m.kind;
      b.append(title,kind);b.addEventListener("click",()=>{const match=(m.aliases||[]).find(a=>a.toLowerCase()===q.toLowerCase().replace(/\s+/g,"-"));selectModule(match||m.id)});$("module-results").append(b);
    }
  }catch(e){if(generation===searchGen)$("module-count").textContent=String(e.message||e)}
}
$("module-search").addEventListener("input",()=>{clearTimeout(searchTimer);searchTimer=setTimeout(searchModules,180)});
async function selectModule(id){
  if(busy)return;
  try{
    module=result(await request({action:"module_inspect",id}));selectedAddress=id;$("module-details").hidden=false;
    $("module-id").textContent=module.id+(module.selected_as?" · "+module.selected_as:"");$("module-title").textContent=module.title;
    $("module-scope").textContent=module.browser_scope;$("module-requirements").textContent=JSON.stringify(module.requirements??[],null,2);
    $("module-config").value=JSON.stringify(module.default_config??{},null,2);$("module-name").value="";
    $("module-app").checked=module.kind==="app"||module.kind==="view"||module.id==="MODULE.CALCULATOR";
    $("module-app").disabled=busy>0||module.kind==="host"||module.kind==="bundle";
    $("generate").disabled=busy>0||module.kind==="bundle";
    $("module-message").textContent=module.kind==="bundle"?"Use the installed CLI to generate all project files.":"";
    for(const b of $("module-results").children)b.setAttribute("aria-pressed",String(b.firstChild?.textContent===module.title));
  }catch(e){$("module-message").textContent=String(e.message||e)}
}
$("generate").addEventListener("click",async()=>{
  if(!module)return;setBusy(1);$("module-message").textContent="Generating stored Alpha source…";
  try{
    const req={action:"module_generate",id:selectedAddress||module.id,config:JSON.parse($("module-config").value),theme:$("theme").value,app:$("module-app").checked};
    if($("module-name").value)req.title=$("module-name").value;
    const r=result(await request(req));setSource(r.source,r.format);
    $("module-message").textContent=r.native_only?"Generated native-only source; permissioned operations cannot run here.":"Real Alpha source generated into the editor.";
    $("editor-message").textContent=$("module-message").textContent;mobilePanel("work-panel",true);
  }catch(e){$("module-message").textContent=String(e.message||e)}finally{setBusy(-1);if(module?.kind==="bundle")$("generate").disabled=true}
});
(async()=>{try{const info=result(await request({action:"info"}));$("version").textContent=info.version;
for(const target of info.terminology_targets||[]){const option=document.createElement("option");option.value=target;option.textContent=target;$("term-target").append(option)}
await searchModules()}catch(e){showError(e)}})();
