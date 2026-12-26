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
  function styled(el,n){
    if(!n.style)return el;
    const name="alpha-style-"+styleRules.length;
    el.classList.add(name);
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
    try { commit(call(1,encoder.encode(JSON.stringify({key,value}))), true); }
    catch(e) { showError(e); if(current) render(current.view); }
  }
  function node(n) {
    const kind=n.kind;
    if (["column","row","section","form"].includes(kind)) {
      const el=element(kind==="form"?"form":kind==="section"?"section":"div","alpha-"+kind);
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
      const el=element(kind==="heading"?"h2":"p","alpha-"+kind,n.text);
      if(kind==="status"){el.setAttribute("role",n.status==="error"?"alert":"status");if(n.status==="loading")el.setAttribute("aria-busy","true");}
      return styled(el,n);
    }
    if(["button","link","submit"].includes(kind)){
      const el=element("button","alpha-"+kind,n.label);
      el.type=kind==="submit"?"submit":"button";
      el.id="alpha-control-"+n.key; el.disabled=n.disabled;
      if(kind!=="submit") el.addEventListener("click",()=>send(n.key,null));
      return styled(el,n);
    }
    if(["input","checkbox","select"].includes(kind)){
      const wrap=element("div","alpha-field");
      const label=element("label","",n.label);
      const el=element(kind==="select"?"select":"input","");
      el.id="alpha-control-"+n.key; label.htmlFor=el.id; el.disabled=n.disabled;
      if(kind==="select"){
        for(const opt of n.options){const o=element("option","",opt.label);o.value=opt.value;el.append(o);}
        el.value=n.value;
      } else if(kind==="checkbox"){
        el.type="checkbox"; el.checked=n.value;
      } else {
        el.type=n.input_type; el.value=n.value; el.required=n.required; el.readOnly=n.readonly;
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
    root.replaceChildren(node(view));
    css.textContent=styleRules.join("\n");
    if(id && id.startsWith("alpha-control-")){
      const replacement=document.getElementById(id);
      if(replacement && !replacement.disabled){
        replacement.focus({preventScroll:true});
        if(start!==null)try {replacement.setSelectionRange(start,end);}catch(_){}
      }
    }
  }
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
  function commit(app, push){
    render(app.view);current=app;error.textContent="";
    if(app.route!==null && location.hash.slice(1)!==hashFor(app)){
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
  if(app.route!==null && location.hash.slice(1) && location.hash.slice(1)!==hashFor(app))try{app=call(3,routeRequest());}catch(_){}
  commit(app,false);
  addEventListener("popstate",()=>{
    if(!current || current.route===null || location.hash.slice(1)===hashFor(current))return;
    try{commit(call(3,routeRequest()),false);}
    catch(e){history.replaceState(null,"","#"+hashFor(current));showError(e);}
  });
})().catch(e=>{document.getElementById("alpha-error").textContent=String(e.message||e);});
