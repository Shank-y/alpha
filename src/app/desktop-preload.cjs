const {contextBridge,ipcRenderer}=require("electron");
contextBridge.exposeInMainWorld("alphaPlatform",Object.freeze({
 request:(alias,message)=>ipcRenderer.invoke("alpha:platform",alias,message),
 onMenu:callback=>ipcRenderer.on("alpha:menu",(_event,alias)=>callback(alias))
}));
