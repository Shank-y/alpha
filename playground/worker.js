// Trusted adapter: no eval, no user-program network access, no native host.
"use strict";
let vm;
const encoder = new TextEncoder(), decoder = new TextDecoder("utf-8",{fatal:true});
const MAX_RESPONSE = 6_291_456;
function dispatch(op, bytes) {
  vm.alpha_playground_reset();
  for (const byte of bytes) if (!vm.alpha_playground_push(byte)) throw Error("Playground input limit");
  vm.alpha_playground_dispatch(op);
  const len = vm.alpha_playground_output_len();
  if (len > MAX_RESPONSE) throw Error("Playground response limit");
  const output = new Uint8Array(len);
  for (let i=0;i<len;i++) output[i]=vm.alpha_playground_output_byte(i);
  return JSON.parse(decoder.decode(output));
}
async function fetchAsset(name, max) {
  const r = await fetch(new URL(name,self.location.href),{cache:"no-store",credentials:"omit",redirect:"error"});
  if (!r.ok) throw Error("Matching Alpha runtime unavailable");
  const reader=r.body.getReader(),parts=[];let len=0;
  for(;;){const {done,value}=await reader.read();if(done)break;len+=value.length;if(len>max){await reader.cancel();throw Error("Runtime asset exceeds limit")}parts.push(value)}
  const bytes=new Uint8Array(len);let offset=0;for(const part of parts){bytes.set(part,offset);offset+=part.length}
  return bytes;
}
const started=(async()=>{
  const [compiler,runtime]=await Promise.all([fetchAsset("alpha_playground.wasm",8_388_608),fetchAsset("alpha_lang.wasm",4_194_304)]);
  const {instance}=await WebAssembly.instantiate(compiler,{});
  vm=instance.exports;
  if (vm.alpha_playground_version()!==1) throw Error("Playground version mismatch");
  const load=dispatch(1,runtime);
  if (!load.ok) throw Error(load.diagnostic?.message||"Runtime unavailable");
  return true;
})();
started.then(()=>self.postMessage({type:"ready"}),e=>self.postMessage({type:"fatal",message:String(e.message||e)}));
self.onmessage=async e=>{
  const id=e.data?.id;
  if (!Number.isSafeInteger(id))return;
  try {
    await started;
    const bytes=encoder.encode(JSON.stringify(e.data.request));
    if(bytes.length>1_048_576)throw Error("Request exceeds 1 MiB");
    const reply=dispatch(0,bytes);
    self.postMessage({type:"result",id,reply});
  } catch(error) {
    self.postMessage({type:"fatal",id,message:String(error.message||error)});
  }
};
