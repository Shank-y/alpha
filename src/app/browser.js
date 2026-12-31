// Alpha's generic DOM adapter. All application state, events, and views are evaluated in Rust/Wasm.
(async () => {
  "use strict";
  const root = document.getElementById("alpha-root");
  const error = document.getElementById("alpha-error");
  const config = JSON.parse(document.getElementById("alpha-config").textContent);
  const bytes = id => Uint8Array.from(atob(document.getElementById(id).textContent.trim()), c => c.charCodeAt(0));
  const encoder = new TextEncoder(), decoder = new TextDecoder("utf-8", {fatal:true});
  const {instance} = await WebAssembly.instantiate(bytes("alpha-wasm"), {});
  const vm = instance.exports;
  if (vm.alpha_browser_version() !== 1) throw Error("Unsupported Alpha browser runtime");
  let current;
  const css=document.createElement("style");
  document.head.append(css);
  let styleRules=[];
  const frames=new Map();
  let requestedFrames=new Map(),frameAssets=new Set();
  function reconcileFrames(){
    for(const [key,f] of frames){if(!requestedFrames.has(key)||requestedFrames.get(key).interval_ms!==f.interval){cancelAnimationFrame(f.raf);frames.delete(key);}}
    for(const [key,n] of requestedFrames){
      if(frames.has(key))continue;
      const f={interval:n.interval_ms,last:0,raf:0};
      const tick=time=>{if(frames.get(key)!==f)return;if(!f.last)f.last=time;
        if(time-f.last>=f.interval){const elapsed=Math.min(1000,Math.floor(time-f.last));f.last=time;send(key,elapsed);}
        if(frames.get(key)===f)f.raf=requestAnimationFrame(tick);
      };
      frames.set(key,f);f.raf=requestAnimationFrame(tick);
    }
    alphaDraw.prune(frameAssets);
  }
  const timers=new Map();
  let requestedTimers=new Map(), openDialog=null, dialogOpener=null;
  const activeRequests=new Map();
  let requestedRequests=new Map();
  let sessionToken=null,sessionEpoch=0;
  const endpoints=config.api?.endpoints||{};
  const endpointFor=n=>Object.hasOwn(endpoints,n.endpoint)?endpoints[n.endpoint]:null;
  const isTransition=e=>["login","password-login","logout"].includes(e?.session);
  function invalidateSession(entry){
    sessionToken=null;
    entry.epoch=++sessionEpoch;
    // A request started for a previous identity can never update the new
    // session or deliver its response/download, even if abort races completion.
    for(const other of activeRequests.values()){
      if(other!==entry&&other.session)other.controller.abort();
    }
  }
  function reconcileRequests(){
    for(const [key,entry] of activeRequests){
      const next=requestedRequests.get(key);
      if(!next||entry.alias!==next.endpoint||entry.body!==next.body){
        entry.controller.abort();activeRequests.delete(key);
      }
    }
    // Process session transitions before newly requested protected operations.
    const pending=[...requestedRequests].sort((a,b)=>Number(isTransition(endpointFor(b[1])))-Number(isTransition(endpointFor(a[1]))));
    for(const [key,n] of pending){
      if(activeRequests.has(key))continue;
      const controller=new AbortController(),endpoint=endpointFor(n);
      const entry={controller,alias:n.endpoint,body:n.body,session:endpoint?.session,epoch:sessionEpoch};
      activeRequests.set(key,entry);
      const currentRequest=()=>activeRequests.get(key)===entry&&(!entry.session||entry.epoch===sessionEpoch);
      const token=sessionToken;
      if(isTransition(endpoint))invalidateSession(entry);
      (async()=>{
        let status=0,body="",error="";
        const timer=setTimeout(()=>controller.abort(),5000);
        try{
          if(!endpoint || location.protocol==="file:")throw Error("API endpoint unavailable");
          const u=new URL(endpoint.path,location.origin);
          if(u.origin!==location.origin)throw Error("API origin denied");
          const options={method:endpoint.method,credentials:"omit",redirect:"error",cache:"no-store",signal:controller.signal,headers:{Accept:"application/json"}};
          if(endpoint.session==="login"){
            const payload=JSON.parse(n.body);
            if(typeof payload!=="string"||!/^[!-~]{32,256}$/.test(payload))throw Error("Invalid login credential");
            options.headers.Authorization="Bearer "+payload;
          }else if(endpoint.session==="password-login"){
            const payload=JSON.parse(n.body);
            if(!payload || typeof payload.user!=="string" || typeof payload.password!=="string" || Object.keys(payload).length!==2)throw Error("Invalid login credential");
          }else if(endpoint.session==="authenticated"||endpoint.session==="logout"){
            if(!token)throw Error("Session required");
            options.headers.Authorization="Bearer "+token;
          }
          if(endpoint.method!=="GET"&&endpoint.session!=="login"&&endpoint.session!=="logout"){options.headers["Content-Type"]="application/json";options.body=n.body;}
          else if(endpoint.method==="GET"&&n.body!=="null")throw Error("GET request payload must be NOTHING");
          const r=await fetch(u,options);
          if(!currentRequest())return;
          status=r.status;
          if(r.body){
            const reader=r.body.getReader(),parts=[];let len=0;
            for(;;){const {done,value}=await reader.read();if(done)break;len+=value.length;if(len>(endpoint.download&&status>=200&&status<300?2097152:65536)){await reader.cancel();throw Error("API response limit");}parts.push(value);}
            const all=new Uint8Array(len);let pos=0;for(const p of parts){all.set(p,pos);pos+=p.length;}
            if(endpoint.download&&status>=200&&status<300){
              const formats={xlsx:["application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",".xlsx"],pdf:["application/pdf",".pdf"],csv:["text/csv",".csv"],text:["text/plain",".txt"]};
              const format=formats[endpoint.download];
              const disposition=r.headers.get("content-disposition")||"";
              const matched=/^attachment; filename="([A-Za-z0-9_-][A-Za-z0-9_.-]{0,79})"$/.exec(disposition);
              if(!format || (r.headers.get("content-type")||"").split(";")[0].toLowerCase()!==format[0] || !matched || !matched[1].endsWith(format[1]))throw Error("Invalid granted download");
              if(!currentRequest())return;
              const url=URL.createObjectURL(new Blob([all],{type:format[0]}));
              const a=document.createElement("a");a.href=url;a.download=matched[1];document.body.append(a);a.click();a.remove();
              setTimeout(()=>URL.revokeObjectURL(url),30000);
              body=JSON.stringify({filename:matched[1],bytes:len});
            }else{
              if(len&&!(r.headers.get("content-type")||"").toLowerCase().includes("application/json"))throw Error("API JSON response required");
              body=decoder.decode(all);
            }
          }
          if(!currentRequest())return;
          if((endpoint.session==="login"||endpoint.session==="password-login")&&status===201){
            const login=JSON.parse(body);
            if(typeof login.token!=="string"||!/^alpha_session_[0-9a-f]{64}$/.test(login.token))throw Error("Invalid session response");
            sessionToken=login.token;
            body=JSON.stringify({expires_in:login.expires_in});
          }
          if(endpoint.session&&status===401)invalidateSession(entry);
        }catch(e){
          if(!currentRequest())return;
          if(isTransition(endpoint))sessionToken=null;
          status=0;body="";error=String(e.message||e).slice(0,256);
        }
        finally{clearTimeout(timer);}
        if(currentRequest())send(key,{status,body,error});
      })();
    }
  }
  function reconcileTimers(){
    for(const [key,t] of timers) {
      const next=requestedTimers.get(key);
      if(!next || next.interval_ms!==t.interval_ms || next.repeat!==t.repeat){
        clearTimeout(t.handle);clearInterval(t.handle);timers.delete(key);
      }
    }
    for(const [key,n] of requestedTimers){
      if(timers.has(key))continue;
      const tick=()=>{if(timers.has(key))send(key,null)};
      const handle=n.repeat?setInterval(tick,n.interval_ms):setTimeout(tick,n.interval_ms);
      timers.set(key,{handle,interval_ms:n.interval_ms,repeat:n.repeat});
    }
  }
  function styled(el,n){
    if(!n.style)return el;
    const name="alpha-style-"+styleRules.length;
    el.classList.add(name);
    if(n.style.base?.["min-height"]==="100vh")el.classList.add("alpha-viewport");
    const decl=map=>Object.entries(map||{}).map(([k,v])=>k+":"+v).join(";");
    const selector="."+name;
    styleRules.push(selector+"{"+decl(n.style.base)+"}"+
      (n.style.compact?"@media(max-width:599px){"+selector+"{"+decl(n.style.compact)+"}}":"")+
      (n.style.wide?"@media(min-width:900px){"+selector+"{"+decl(n.style.wide)+"}}":""));
    return el;
  }
  function call(op, input) {
    vm.alpha_reset_input();
    for (const byte of input) if (!vm.alpha_push_byte(byte)) throw Error("Alpha command too large");
    vm.alpha_dispatch(op);
    const n = vm.alpha_output_len();
    if (n > 1500000) throw Error("Alpha response too large");
    const result = JSON.parse(decoder.decode(Uint8Array.from({length:n}, (_,i) => vm.alpha_output_byte(i))));
    if (!result.ok) throw Error(result.error);
    return result.app;
  }
  function showError(e) { error.textContent = String(e.message || e); }
  function element(tag, cls, label) {
    const item=document.createElement(tag);
    if(cls) item.className=cls;
    if(label !== undefined) item.textContent=label;
    return item;
  }
  function send(key, value) {
    try { commit(call(1,encoder.encode(JSON.stringify({key,value}))), true, frames.has(key)); }
    catch(e) { showError(e); if(current) render(current.view); }
  }
  let lifecycle=new Set();
  if(config.platform?.mode==="desktop"&&window.alphaPlatform)window.alphaPlatform.onMenu(alias=>{if(config.platform.capabilities[alias]!=="menu.event")return;for(const el of root.querySelectorAll(".alpha-platform"))if(el.dataset.capability===alias&&!el.disabled)send(el.id.slice("alpha-control-".length),{ok:true,value:"Menu selected"});});
  const platformBusy=new Set();
  async function platformRequest(n){
    if(platformBusy.has(n.key)) return;
    platformBusy.add(n.key);
    let outcome={ok:false,value:"Capability denied"};
    const grants=config.platform?.capabilities||{};
    const op=Object.hasOwn(grants,n.capability)?grants[n.capability]:null;
    try{
      if(op && config.platform.mode==="simulator"){
        const sample={"camera.capture":{simulated:true,mime:"image/png"},"storage.pick_text":"Sample text","notification.show":"Simulated notification","dialog.message":"Acknowledged","menu.event":"Simulated menu"};
        if(Object.hasOwn(sample,op))outcome={ok:true,value:sample[op]};
      }else if(op && config.platform.mode==="desktop" && window.alphaPlatform){
        outcome=await window.alphaPlatform.request(n.capability,n.message);
      }
      if(!outcome||typeof outcome.ok!=="boolean"||JSON.stringify(outcome).length>65536)throw Error("Invalid platform response");
    }catch(_){outcome={ok:false,value:"Capability unavailable"};}
    finally{platformBusy.delete(n.key);}
    if(document.getElementById("alpha-control-"+n.key)?.dataset.capability===n.capability)send(n.key,outcome);
  }
  document.addEventListener("visibilitychange",()=>{for(const key of [...lifecycle])send(key,document.hidden?"inactive":"active");});
  function node(n) {
    const kind=n.kind;
    const semantic={list:"ul",item:"li",table:"table",table_head:"thead",table_body:"tbody",table_row:"tr",table_header:"th",table_cell:"td"};
    if (["column","row","section","form"].includes(kind)||Object.hasOwn(semantic,kind)) {
      const el=element(semantic[kind]||(kind==="form"?"form":kind==="section"?"section":"div"),"alpha-"+kind);
      if(kind==="table_header")el.scope="col";
      if(n.label) el.setAttribute("aria-label",n.label);
      if(n.key && kind!=="form") el.id="alpha-component-"+n.key;
      if(kind==="form"){
        el.id="alpha-control-"+n.key;
        el.addEventListener("submit",e=>{e.preventDefault();if(!n.disabled)send(n.key,null);});
      }
      for(const child of n.children) el.append(node(child));
      return styled(el,n);
    }
    if(["heading","text","status"].includes(kind)){
      const el=element(kind==="heading"?"h"+(n.level||2):"p","alpha-"+kind,n.text);
      if(kind==="status"){el.setAttribute("role",n.status==="error"?"alert":"status");if(n.status==="loading")el.setAttribute("aria-busy","true");}
      return styled(el,n);
    }
    if(kind==="platform"){
      const el=element("button","alpha-platform",n.label);
      el.type="button";el.id="alpha-control-"+n.key;el.disabled=n.disabled;el.dataset.capability=n.capability;
      el.addEventListener("click",()=>{if(!n.disabled)platformRequest(n);});return styled(el,n);
    }
    if(kind==="lifecycle"){const el=element("span","alpha-lifecycle");el.hidden=true;if(!n.disabled)lifecycle.add(n.key);return el;}
    if(kind==="button"&&n.local_download===true){
      const el=element("button","alpha-button",n.label);el.type="button";el.id="alpha-control-"+n.key;el.disabled=n.disabled;
      el.addEventListener("click",e=>{
        if(n.disabled||!e.isTrusted)return;
        const url=URL.createObjectURL(new Blob([n.content],{type:"text/csv;charset=utf-8"}));
        const a=document.createElement("a");a.href=url;a.download=n.filename;document.body.append(a);a.click();a.remove();
        setTimeout(()=>URL.revokeObjectURL(url),1000);
      });
      return styled(el,n);
    }
    if(["button","link","submit"].includes(kind)){
      const el=element("button","alpha-"+kind,n.label);
      el.type=kind==="submit"?"submit":"button";
      if(n.accessible_label)el.setAttribute("aria-label",n.accessible_label);
      if(kind==="button"&&typeof n.expanded==="boolean")el.setAttribute("aria-expanded",String(n.expanded));
      el.id="alpha-control-"+n.key; el.disabled=n.disabled;
      if(kind!=="submit") el.addEventListener("click",()=>send(n.key,null));
      return styled(el,n);
    }
    if(kind==="anchor"){
      const el=element("a","alpha-anchor",n.label);
      el.id="alpha-control-"+n.key;
      el.href="#"+hashFor({route:n.route,params:n.params});
      if(n.disabled){el.setAttribute("aria-disabled","true");el.tabIndex=-1;el.removeAttribute("href");}
      el.addEventListener("click",e=>{e.preventDefault();if(!n.disabled)send(n.key,null);});
      return styled(el,n);
    }
    if(["canvas","svg","scene3d","chart"].includes(kind)){
      const el=kind==="svg"||kind==="chart"?document.createElementNS("http://www.w3.org/2000/svg","svg"):document.createElement("canvas");
      el.setAttribute("class","alpha-scene");
      for(const a of Object.values(n.assets||{}))frameAssets.add(alphaDraw.assetURL(a));
      alphaDraw.scene(el,n);
      if(kind!=="chart"){
        el.id="alpha-control-"+n.key;el.tabIndex=n.disabled?-1:0;
        const keys=new Set(["ArrowUp","ArrowDown","ArrowLeft","ArrowRight","Space","a","d","w","s","Enter"]);
        for(const [event,type] of [["keydown","key_down"],["keyup","key_up"]])el.addEventListener(event,e=>{
          const k=e.key===" "?"Space":e.key.length===1?e.key.toLowerCase():e.key;
          if(!n.disabled&&keys.has(k)){e.preventDefault();send(n.key,{type,key:k});}
        });
        for(const [event,type] of [["pointerdown","pointer_down"],["pointerup","pointer_up"],["pointermove","pointer_move"]])el.addEventListener(event,e=>{
          if(n.disabled)return;if(type==="pointer_move"&&!e.buttons)return;
          const bounds=el.getBoundingClientRect();if(!bounds.width||!bounds.height)return;
          const x=Math.max(0,Math.min(n.width,Math.round((e.clientX-bounds.left)*n.width/bounds.width)));
          const y=Math.max(0,Math.min(n.height,Math.round((e.clientY-bounds.top)*n.height/bounds.height)));
          if(type==="pointer_down")el.focus({preventScroll:true});send(n.key,{type,x,y});
        });
      }
      return styled(el,n);
    }
    if(kind==="frame"){const el=element("span","alpha-frame");el.hidden=true;if(!n.disabled)requestedFrames.set(n.key,n);return el;}
    if(kind==="request"){
      const el=element("span","alpha-request");el.hidden=true;
      if(!n.disabled)requestedRequests.set(n.key,n);
      return el;
    }
    if(kind==="timer"){
      const el=element("span","alpha-timer");el.hidden=true;
      if(!n.disabled)requestedTimers.set(n.key,n);
      return el;
    }
    if(["image","audio","video"].includes(kind)){
      const el=element(kind==="image"?"img":kind,"alpha-"+kind);
      el.src="data:"+n.mime+";base64,"+n.data;
      if(kind==="image"){el.alt=n.label;el.loading="lazy";}
      else{el.controls=true;el.preload="metadata";el.setAttribute("aria-label",n.label);}
      return styled(el,n);
    }
    if(kind==="dialog"){
      const el=element("dialog","alpha-dialog");
      el.id="alpha-control-"+n.key;el.setAttribute("aria-label",n.label);
      for(const child of n.children)el.append(node(child));
      if(n.open){
        openDialog=el;
        el.addEventListener("cancel",e=>{e.preventDefault();send(n.key,null);});
        const close=element("button","alpha-dialog-close","Close");
        close.type="button";close.addEventListener("click",()=>send(n.key,null));el.append(close);
      }
      return styled(el,n);
    }
    if(["input","checkbox","select"].includes(kind)){
      const wrap=element("div","alpha-field");
      const label=element("label","",n.label);
      const el=element(kind==="select"?"select":n.input_type==="textarea"?"textarea":"input","");
      el.id="alpha-control-"+n.key; label.htmlFor=el.id; el.disabled=n.disabled;
      if(kind==="select"){
        for(const opt of n.options){const o=element("option","",opt.label);o.value=opt.value;el.append(o);}
        el.value=n.value;
      } else if(kind==="checkbox"){
        el.type="checkbox"; el.checked=n.value;
      } else {
        if(n.input_type!=="textarea")el.type=n.input_type; if(n.input_type==="password")el.autocomplete="off"; el.value=n.value; el.required=n.required; el.readOnly=n.readonly;
        if(n.error){const msg=element("p","alpha-field-error",n.error);msg.id="alpha-field-error-"+n.key;el.setAttribute("aria-describedby",msg.id);el.setAttribute("aria-invalid","true");wrap.append(msg);}
      }
      wrap.prepend(label,el);
      el.addEventListener(kind==="input"?"input":"change",()=>send(n.key,kind==="checkbox"?el.checked:el.value));
      return styled(wrap,n);
    }
    throw Error("Unknown Alpha view type");
  }
  function render(view){
    const active=document.activeElement;
    const id=active && active.id;
    let start=null,end=null;
    try {start=active.selectionStart;end=active.selectionEnd;} catch(_){}
    styleRules=[];
    requestedTimers=new Map();
    requestedRequests=new Map();
    requestedFrames=new Map();frameAssets=new Set();lifecycle=new Set();
    const wasDialog=!!openDialog;openDialog=null;
    root.replaceChildren(node(view));
    reconcileTimers();
    reconcileRequests();
    reconcileFrames();
    if(openDialog){if(!wasDialog)dialogOpener=id;openDialog.showModal();}
    else if(wasDialog && dialogOpener){document.getElementById(dialogOpener)?.focus({preventScroll:true});dialogOpener=null;}
    css.textContent=styleRules.join("\n");
    if(id && id.startsWith("alpha-control-")){
      const replacement=document.getElementById(id);
      if(replacement && !replacement.disabled && replacement.getAttribute("aria-disabled")!=="true" && (!openDialog || openDialog.contains(replacement))){
        replacement.focus({preventScroll:true});
        if(start!==null)try {replacement.setSelectionRange(start,end);}catch(_){}
      } else if(!openDialog && !wasDialog && replacement){
        root.querySelector("button:not([disabled]), input:not([disabled]), select:not([disabled]), a[href]")?.focus({preventScroll:true});
      }
    }
  }
  // Studio intentionally embeds generated apps in an opaque-origin srcdoc
  // sandbox. Routes still live in the checked VM; URL/history navigation is
  // only available in standalone apps, not in that isolated preview.
  const urlRouting=location.href.split("#")[0]!=="about:srcdoc";
  function hashFor(app){
    const query=new URLSearchParams(Object.entries(app.params||{})).toString();
    return app.route+(query?"?"+query:"");
  }
  function routeRequest(){
    const raw=location.hash.slice(1);
    const i=raw.indexOf("?");
    const route=i<0?raw:raw.slice(0,i);
    const params=Object.create(null);
    for(const [k,v] of new URLSearchParams(i<0?"":raw.slice(i+1))){
      if(Object.hasOwn(params,k))throw Error("Duplicate route parameter");
      params[k]=v;
    }
    return encoder.encode(JSON.stringify({route,params}));
  }
  // In a frame loop preserve unchanged controls in the real DOM. Only
  // update compatible drawing/text leaves; structural changes use normal render.
  function patchFrame(before,after){
    const edits=[],assets=new Set();
    const equal=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
    const omit=(n,fields)=>Object.fromEntries(Object.entries(n).filter(([k])=>!fields.includes(k)));
    function visit(a,b,el){
      if(!el||a.kind!==b.kind)return false;
      if(["canvas","svg","scene3d","chart"].includes(b.kind)){
        for(const value of Object.values(b.assets||{}))assets.add(alphaDraw.assetURL(value));
        if(equal(a,b))return true;
        const variable=["commands","assets","vertices","edges","yaw","pitch","scale","color"];
        if(!equal(omit(a,variable),omit(b,variable)))return false;
        edits.push(()=>alphaDraw.scene(el,b));return true;
      }
      if(equal(a,b))return true;
      if(["heading","text","status"].includes(b.kind)&&equal(omit(a,["text"]),omit(b,["text"]))){
        edits.push(()=>el.textContent=b.text);return true;
      }
      if(!["column","row","section"].includes(b.kind)||!equal(omit(a,["children"]),omit(b,["children"]))||a.children.length!==b.children.length||el.children.length!==b.children.length)return false;
      return a.children.every((child,i)=>visit(child,b.children[i],el.children[i]));
    }
    if(!visit(before,after,root.firstElementChild))return false;
    for(const edit of edits)edit();
    function collect(n){for(const value of Object.values(n.assets||{}))assets.add(alphaDraw.assetURL(value));for(const child of n.children||[])collect(child);}
    collect(after);alphaDraw.prune(assets);
    return true;
  }
  function commit(app, push, frame=false){
    if(!frame||!current||!patchFrame(current.view,app.view))render(app.view);current=app;root.dataset.alphaReady="true";error.textContent="";
    if(urlRouting && app.route!==null && location.hash.slice(1)!==hashFor(app)){
      const hash="#"+hashFor(app);
      if(push)history.pushState(null,"",hash);else history.replaceState(null,"",hash);
    }
    if(config.storage)try {localStorage.setItem(config.storage,app.snapshot);}catch(_){error.textContent="Local saving unavailable";}
  }
  let app=call(0,bytes("alpha-program"));
  if(config.storage)try{
    const saved=localStorage.getItem(config.storage);
    if(saved!==null) app=call(2,encoder.encode(saved));
  }catch(_){try{localStorage.removeItem(config.storage);}catch(_){}}
  if(urlRouting && app.route!==null && location.hash.slice(1) && location.hash.slice(1)!==hashFor(app))try{app=call(3,routeRequest());}catch(_){}
  commit(app,false);
  addEventListener("popstate",()=>{
    if(!urlRouting || !current || current.route===null || location.hash.slice(1)===hashFor(current))return;
    try{commit(call(3,routeRequest()),false);}
    catch(e){history.replaceState(null,"","#"+hashFor(current));showError(e);}
  });
})().catch(e=>{document.getElementById("alpha-error").textContent=String(e.message||e);});
