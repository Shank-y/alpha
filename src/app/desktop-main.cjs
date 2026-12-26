// Generic Alpha shell. No access to a shell, arbitrary paths, or network APIs.
const {app,BrowserWindow,Menu,dialog,Notification,ipcMain}=require("electron");
const fs=require("node:fs/promises"),path=require("node:path");
const policy=require("./platform.json");
let win;
const grant=alias=>typeof alias==="string"&&Object.hasOwn(policy.capabilities,alias)?policy.capabilities[alias]:null;
const result=(ok,value)=>({ok,value});
ipcMain.handle("alpha:platform",async (e,alias,message)=>{
  if(!win||e.sender!==win.webContents||e.senderFrame!==win.webContents.mainFrame||typeof message!=="string"||message.length>1024)return result(false,"Denied");
  try {
    switch(grant(alias)){
      case "dialog.message":await dialog.showMessageBox(win,{message,type:"info",buttons:["OK"]});return result(true,"Acknowledged");
      case "storage.pick_text":{
        const selected=await dialog.showOpenDialog(win,{properties:["openFile"],filters:[{name:"Text",extensions:["txt","csv","json","md"]}]});
        if(selected.canceled)return result(false,"Cancelled");
        const f=await fs.open(selected.filePaths[0],"r");try{
          const st=await f.stat();if(!st.isFile()||st.size>32768)return result(false,"File too large");
          const b=Buffer.alloc(32769),{bytesRead}=await f.read(b,0,b.length,0);
          if(bytesRead>32768)return result(false,"File too large");
          return result(true,new TextDecoder("utf-8",{fatal:true}).decode(b.subarray(0,bytesRead)));
        }finally{await f.close();}
      }
      case "notification.show":
        if(!Notification.isSupported())return result(false,"Notifications unavailable");
        new Notification({title:"Alpha",body:message}).show();return result(true,"Shown");
      case "menu.event":return result(true,"Menu ready; use the Alpha menu");
      default:return result(false,"Denied or unsupported");
    }
  }catch(_){return result(false,"Operation unavailable");}
});
app.whenReady().then(()=>{
  win=new BrowserWindow({width:900,height:720,webPreferences:{preload:path.join(__dirname,"preload.cjs"),contextIsolation:true,sandbox:true,nodeIntegration:false,webSecurity:true}});
  win.webContents.setWindowOpenHandler(()=>({action:"deny"}));
  win.webContents.on("will-navigate",e=>e.preventDefault());
  win.webContents.session.setPermissionRequestHandler((_w,_p,cb)=>cb(false));
  win.webContents.session.setPermissionCheckHandler(()=>false);
  const submenu=Object.keys(policy.capabilities).filter(a=>grant(a)==="menu.event").map(alias=>({label:alias,click:()=>win.webContents.send("alpha:menu",alias)}));
  Menu.setApplicationMenu(Menu.buildFromTemplate([{label:"Alpha",submenu:[...submenu,{role:"quit"}]}]));
  win.loadFile(path.join(__dirname,"index.html"));
});
app.on("window-all-closed",()=>app.quit());
