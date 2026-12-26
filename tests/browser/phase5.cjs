const assert=require("node:assert/strict");
const fs=require("node:fs");
(async()=>{
 const html=fs.readFileSync(process.argv[2],"utf8");
 const get=id=>Buffer.from(html.match(new RegExp('<script id="'+id+'" type="application/octet-stream">([^<]+)</script>'))[1],"base64");
 const {instance}=await WebAssembly.instantiate(get("alpha-wasm"),{});
 const vm=instance.exports;
 const call=(op,bytes)=>{
  vm.alpha_reset_input();for(const b of Buffer.from(bytes))assert.equal(vm.alpha_push_byte(b),1);
  assert.equal(vm.alpha_dispatch(op),1);
  return JSON.parse(Buffer.from(Array.from({length:vm.alpha_output_len()},(_,i)=>vm.alpha_output_byte(i))).toString("utf8")).app;
 };
 const first=call(0,get("alpha-program"));
 assert.equal(first.view.children[2].text,"Ready");
 const computed=call(1,JSON.stringify({key:"compute",value:null}));
 assert.equal(computed.view.children[2].text,"0.30 | 0201 | 1 | 23");
 console.log("Phase 5 exact decimal, byte order, graphemes and tensor calculation through real Wasm passed");
})().catch(e=>{console.error(e);process.exitCode=1;});
