// Fixed generic scene renderer. The app supplies checked geometry and state.
const alphaDraw=(()=>{
  const NS="http://www.w3.org/2000/svg";
  let spriteCache=new Map();
  const generations=new WeakMap();
  function assetURL(a){return "data:"+a.mime+";base64,"+a.data;}
  function scene(el,n){
    const generation=(generations.get(el)||0)+1;generations.set(el,generation);
    if(n.kind==="svg"||n.kind==="chart"){
      el.replaceChildren();
      el.setAttribute("viewBox",`0 0 ${n.width} ${n.height}`);
      el.setAttribute("width",n.width);el.setAttribute("height",n.height);
      el.setAttribute("role","img");el.setAttribute("aria-label",n.label);
      for(const d of n.commands){
        const tag=d.kind==="sprite"?"image":d.kind;
        const e=document.createElementNS(NS,tag);
        const attr=(k,v)=>e.setAttribute(k,String(v));
        if(d.kind==="rect"||d.kind==="sprite"){
          attr("x",d.x);attr("y",d.y);attr("width",d.w);attr("height",d.h);
          if(d.kind==="sprite")attr("href",assetURL(n.assets[d.asset]));else attr("fill",d.color);
        }else if(d.kind==="circle"){attr("cx",d.x);attr("cy",d.y);attr("r",d.r);attr("fill",d.color);}
        else if(d.kind==="line"){for(const k of ["x1","y1","x2","y2"])attr(k,d[k]);attr("stroke",d.color);attr("stroke-width",d.width);}
        else{attr("x",d.x);attr("y",d.y);attr("font-size",d.size);attr("fill",d.color);e.textContent=d.text;}
        el.append(e);
      }
      return;
    }
    el.width=n.width;el.height=n.height;el.setAttribute("aria-label",n.label);
    const ctx=el.getContext("2d");
    function paint(){
      if(generations.get(el)!==generation||(!el.isConnected && el.parentNode===null))return;
      ctx.clearRect(0,0,n.width,n.height);
      if(n.kind==="scene3d"){
        const yaw=n.yaw*Math.PI/180,pitch=n.pitch*Math.PI/180;
        const points=n.vertices.map(([x,y,z])=>{
          const x1=x*Math.cos(yaw)+z*Math.sin(yaw),z1=-x*Math.sin(yaw)+z*Math.cos(yaw);
          const y1=y*Math.cos(pitch)-z1*Math.sin(pitch);
          return [n.width/2+x1*n.scale,n.height/2-y1*n.scale];
        });
        ctx.strokeStyle=n.color;ctx.lineWidth=2;
        for(const[a,b]of n.edges){ctx.beginPath();ctx.moveTo(...points[a]);ctx.lineTo(...points[b]);ctx.stroke();}
        return;
      }
      for(const d of n.commands){
        ctx.fillStyle=d.color||"#000000";ctx.strokeStyle=d.color||"#000000";
        if(d.kind==="rect")ctx.fillRect(d.x,d.y,d.w,d.h);
        else if(d.kind==="circle"){ctx.beginPath();ctx.arc(d.x,d.y,d.r,0,Math.PI*2);ctx.fill();}
        else if(d.kind==="line"){ctx.beginPath();ctx.lineWidth=d.width;ctx.moveTo(d.x1,d.y1);ctx.lineTo(d.x2,d.y2);ctx.stroke();}
        else if(d.kind==="text"){ctx.font=d.size+"px system-ui";ctx.fillText(d.text,d.x,d.y);}
        else if(d.kind==="sprite"){
          const src=assetURL(n.assets[d.asset]);let image=spriteCache.get(src);
          if(!image){image=new Image();spriteCache.set(src,image);image.src=src;}
          if(image.complete&&image.naturalWidth)ctx.drawImage(image,d.x,d.y,d.w,d.h);
          else if(!image.complete)image.addEventListener("load",paint,{once:true});
        }
      }
    }
    // Paint after attachment, so decoded sprites cannot write into detached views.
    queueMicrotask(paint);
  }
  function prune(active){for(const k of spriteCache.keys())if(!active.has(k))spriteCache.delete(k);}
  return {scene,prune,assetURL};
})();
