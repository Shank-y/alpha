// Exercise the real exported Rust runtime independently of the DOM adapter.
const assert=require("node:assert/strict");
const fs=require("node:fs");
async function load(file){
 const html=fs.readFileSync(file,"utf8");
 const get=id=>Buffer.from(html.match(new RegExp('<script id="'+id+'" type="application/octet-stream">([^<]+)</script>'))[1],"base64");
 const {instance}=await WebAssembly.instantiate(get("alpha-wasm"),{});
 const vm=instance.exports;
 assert.equal(vm.alpha_browser_version(),1);
 const call=(op,bytes)=>{
   vm.alpha_reset_input();
   for(const b of Buffer.from(bytes))assert.equal(vm.alpha_push_byte(b),1);
   const ok=vm.alpha_dispatch(op);
   const len=vm.alpha_output_len();
   const data=JSON.parse(Buffer.from(Array.from({length:len},(_,i)=>vm.alpha_output_byte(i))).toString("utf8"));
   assert.equal(Boolean(ok),data.ok);
   return data;
 };
 const init=call(0,get("alpha-program"));
 assert.equal(init.ok,true);
 return {call,init};
}
(async()=>{
 const game=await load(process.argv[2]);
 const move=game.call(1,JSON.stringify({key:"cell-0",value:null}));
 assert.equal(move.ok,true);
 assert.deepEqual(JSON.parse(move.app.snapshot).board,["X","","","","O","","","",""]);
 assert.equal(game.call(1,JSON.stringify({key:"cell-0",value:null})).ok,false);
 assert.equal(game.call(1,JSON.stringify({key:"cell-1",value:5})).ok,false);
 const note=await load(process.argv[3]);
 assert.match(note.init.app.snapshot,/"count":9007199254740992/);
 const next=note.call(1,JSON.stringify({key:"increment",value:null}));
 assert.match(next.app.snapshot,/"count":9007199254740993/);
 const max=next.app.snapshot.replace("9007199254740993","9223372036854775807");
 assert.equal(note.call(2,max).ok,true);
 assert.equal(note.call(1,JSON.stringify({key:"increment",value:null})).ok,false);
 const after=note.call(1,JSON.stringify({key:"name",value:"🧪"}));
 assert.match(after.app.snapshot,/"count":9223372036854775807/);
 assert.equal(JSON.parse(after.app.snapshot).name,"🧪");
 assert.equal(note.call(2,'{"wrong":true}').ok,false);
 const route=note.call(3,JSON.stringify({route:"notes",params:{tab:"work"}}));
 assert.deepEqual(route.app.params,{tab:"work"});
 assert.equal(note.call(3,JSON.stringify({route:"unknown",params:{}})).ok,false);
 assert.equal(note.call(1,'{"key":"name","value":"x","extra":1}').ok,false);
 console.log("Real Rust WebAssembly ABI: moves, exact i64, overflow atomicity, Unicode, restore and invalid event checks PASS");
})().catch(e=>{console.error(e);process.exitCode=1;});
