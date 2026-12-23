const w=640,h=480;
type Brush = CanvasRenderingContext2D;
function line(c:Brush,a:number[],b:number[],color:string,width=1){
  c.strokeStyle=color;c.lineWidth=width;c.beginPath();c.moveTo(a[0],a[1]);c.lineTo(b[0],b[1]);c.stroke()
}
const smooth=(x:number)=>x*x*(3-2*x),mix=(a:number,b:number,x:number)=>a+(b-a)*x;

function prepare(){
  let seed=173;
  function random(){seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296}
  const noise=Float32Array.from({length:65536},random);
  function sample(x:number,y:number){
    const i=(Math.floor(x)+256*Math.floor(y))&65535;
    const u=smooth(x-Math.floor(x)),v=smooth(y-Math.floor(y));
    return mix(mix(noise[i],noise[(i+1)&65535],u),mix(noise[(i+256)&65535],noise[(i+257)&65535],u),v);
  }
  // Precompute an orthographic survey. Each vertical strip has a back layer
  // (sampled elevations) and a transient wireframe (the measuring plane).
  const surface=()=>Object.assign(document.createElement("canvas"),{width:w,height:h});
  const base=surface(), mesh=surface(), trace=surface();
  const paper=base.getContext("2d"),land=mesh.getContext("2d"),sensor=trace.getContext("2d");
  if(!paper||!land||!sensor)return null;
  paper.fillStyle="#09151b";paper.fillRect(0,0,w,h);
  function point(x:number,y:number){
    const a=x+y*.26,b=y-x*.18;
    const z=sample(a/180+30,b/148+40)*.62+sample(a/80+30,b/76+40)*.25+sample(a/32+30,b/32+40)*.1+sample(a/13+30,b/13+40)*.03;
    const v=Math.max(0,z-.26)*174;
    return [x,y*.72+53-v,v];
  }
  for(let y=-80;y<800;y+=4){
    for(let x=0;x<w;x+=4){
      const a=point(x,y),b=point(x+4,y),d=point(x,y+4),e=point(x+4,y+4);
      const slope=Math.min(1,Math.max(0,.45+(a[2]-b[2]+a[2]-d[2])*.075));
      const level=Math.min(1,a[2]/80);
      paper.fillStyle="rgba(76,155,180,"+(.09+level*.17)+")";
      paper.fillRect(a[0],a[1],1.15,1.15);
      land.fillStyle="rgba(66,168,203,"+(.035+level*.14*slope)+")";
      land.fillRect(a[0],a[1],4,3);
      land.fillStyle="rgba(161,227,245,"+(.18+level*slope*.65)+")";
      land.fillRect(a[0],a[1],1.4,1.4);
      if(y%12===0)line(sensor,a,b,"#80dafaac",.9);
      if(x%12===0)line(sensor,a,d,"#50b7db8c",.9);
      // Interpolate constant-elevation contours across each cell.
      const corners=[a,b,e,d,a];
      for(let altitude=Math.ceil(Math.min(a[2],b[2],d[2],e[2])/8)*8;altitude<=Math.max(a[2],b[2],d[2],e[2]);altitude+=8){
        const ends=[];
        for(let k=0;k<4;k++){
          const p=corners[k],q=corners[k+1];
          if((p[2]<altitude)===(q[2]<altitude))continue;
          const f=(altitude-p[2])/(q[2]-p[2]);
          ends.push([mix(p[0],q[0],f),mix(p[1],q[1],f)]);
        }
        if(ends.length>=2){
          line(land,ends[0],ends[1],altitude%32?"#4c9abd99":"#9bddefda",altitude%32?.85:1.35);
          line(paper,ends[0],ends[1],"#38627560",.8);
        }
      }
    }
  }
  for(let y=0;y<h;y+=80)for(let x=0;x<w;x+=80){
    line(paper,[x-3,y],[x+3,y],"#6796a699");line(paper,[x,y-3],[x,y+3],"#6796a699");
  }
  return {base,mesh,trace};
}

type Layers=NonNullable<ReturnType<typeof prepare>>;
let layers: Layers | null=null;
function draw(ctx:Brush,{base,mesh,trace}:Layers,t:number){
  ctx.drawImage(base,0,0);
  const r=(1-(1-t)**1.48)*450;
  ctx.globalCompositeOperation="lighter";
  for(let x=0;x<w;x+=2){
    const d=r-Math.abs(x-w/2);
    if(d<0)continue;
    ctx.globalAlpha=smooth(Math.min(1,d/12))*(1-smooth(Math.min(1,d/440)))*smooth(Math.min(1,(1-t)/.23));
    ctx.drawImage(mesh,x,0,2,h,x,0,2,h);
    ctx.globalAlpha*=Math.exp(-d/63);
    ctx.drawImage(trace,x,0,2,h,x,0,2,h);
  }
  ctx.globalAlpha=1;ctx.globalCompositeOperation="source-over";
  for(const edge of [w/2-r,w/2+r]){
    if(edge<0||edge>w)continue;
    line(ctx,[edge,0],[edge,h],"#9de2fa80",1);
    for(let y=0;y<h;y+=16){
      const n=y%80===0?8:3;
      line(ctx,[edge-n,y],[edge+n,y],"#ceefffcc",1);
    }
  }
}

export function terrainScan(canvas:HTMLCanvasElement){
  const ctx=canvas.getContext("2d",{alpha:false});
  if(!ctx)return;
  const data=layers??=prepare();
  if(!data)return;
  const reduce=matchMedia("(prefers-reduced-motion: reduce)");
  const start=performance.now();
  let frame=0;
  const animate=(now:number)=>{
    draw(ctx,data,((now-start)%2920)/2920);
    frame=requestAnimationFrame(animate);
  }
  const run=()=>{
    cancelAnimationFrame(frame);
    if(reduce.matches)draw(ctx,data,.27);
    else animate(performance.now());
  }
  reduce.addEventListener("change",run);
  run();
  return {destroy(){
    cancelAnimationFrame(frame);
    reduce.removeEventListener("change",run);
  }};
}
