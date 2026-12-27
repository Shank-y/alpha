const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {execFileSync} = require("node:child_process");
const alpha = path.resolve(process.argv[2]);
const wasm = path.resolve(process.argv[3]);
(async()=>{
  const dir = fs.mkdtempSync(path.join(os.tmpdir(),"alpha-abi-boundary-"));
  try {
    const appFile = path.join(dir,"app.alc");
    execFileSync(alpha,["build","examples/apps/tictactoe.alpha",appFile]);
    const hostSource = path.join(dir,"denied.alpha"), hostFile = path.join(dir,"denied.alc");
    fs.writeFileSync(hostSource,'Show host_read_text("fictional")');
    execFileSync(alpha,["build",hostSource,hostFile]);
    const {instance} = await WebAssembly.instantiate(fs.readFileSync(wasm),{});
    const vm = instance.exports;
    function call(op,bytes){
      vm.alpha_reset_input();
      for(const b of bytes)assert.equal(vm.alpha_push_byte(b),1);
      const ok=vm.alpha_dispatch(op);
      const length=vm.alpha_output_len();
      assert(length<1_500_000);
      const data=Buffer.from(Array.from({length},(_,i)=>vm.alpha_output_byte(i)));
      const reply=JSON.parse(data.toString("utf8"));
      assert.equal(Boolean(ok),reply.ok);
      return reply;
    }
    assert.equal(call(0,fs.readFileSync(appFile)).ok,true);
    assert.equal(call(0,Buffer.from("invalid bytecode")).ok,false);
    const stale=call(1,Buffer.from(JSON.stringify({key:"b0",value:null})));
    assert.equal(stale.ok,false);
    assert.match(stale.error,/application not initialized/);
    assert.equal(call(0,fs.readFileSync(appFile)).ok,true);
    const host=fs.readFileSync(hostFile),size=Buffer.alloc(4);
    size.writeUInt32LE(host.length);
    const denied=call(4,Buffer.concat([size,host,Buffer.from("[]")]));
    assert.equal(denied.ok,false);
    assert.match(denied.error,/host capability denied/);
    console.log("Wasm ABI: failed app replacement clears state; host access denied");
  }finally{fs.rmSync(dir,{force:true,recursive:true})}
})().catch(e=>{console.error(e);process.exitCode=1});
