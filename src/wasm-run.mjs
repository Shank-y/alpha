// Generic hostless Alpha Core runner. No application logic.
import {readFile} from "node:fs/promises";
const program=await readFile(new URL("./program.alp",import.meta.url));
const wasm=await readFile(new URL("./runtime.wasm",import.meta.url));
const inputs=Buffer.from(JSON.stringify(process.argv.slice(2)),"utf8");
const size=Buffer.alloc(4);size.writeUInt32LE(program.length);
const {instance}=await WebAssembly.instantiate(wasm,{});
const vm=instance.exports;if(vm.alpha_browser_version()!==1)throw Error("Unsupported runtime");
vm.alpha_reset_input();
for(const b of Buffer.concat([size,program,inputs]))if(!vm.alpha_push_byte(b))throw Error("input too large");
const ok=vm.alpha_dispatch(4);
const result=JSON.parse(Buffer.from(Array.from({length:vm.alpha_output_len()},(_,i)=>vm.alpha_output_byte(i))).toString("utf8"));
if(!ok){console.error(result.error);process.exitCode=1;}else process.stdout.write(result.output);
