// The sprite stays at its original scale, even for the small off-map glyph.
export function markerOffset(pixels:Uint8ClampedArray,size:number){
  let left=size,top=size,right=-1,bottom=-1;
  for(let y=0;y<size;y++)for(let x=0;x<size;x++){
    if(!pixels[(y*size+x)*4+3])continue;
    left=Math.min(left,x);
    right=Math.max(right,x);
    top=Math.min(top,y);
    bottom=Math.max(bottom,y);
  }
  if(right<0)return {x:0,y:0};
  return {x:(size-left-right-1)*1.5/size,y:(size-top-bottom-1)*1.5/size};
}

const offsets=new Map<string,Promise<{x:number;y:number}>>();
export function spriteOffset(url:string){
  const cached=offsets.get(url);
  if(cached)return cached;
  const image=new Image();
  image.src=url;
  const pending=image.decode().then(()=>{
    const size=image.naturalWidth;
    if(!size||size>64||size!==image.naturalHeight)return {x:0,y:0};
    const canvas=document.createElement("canvas");
    canvas.width=canvas.height=size;
    const ctx=canvas.getContext("2d");
    if(!ctx)return {x:0,y:0};
    ctx.drawImage(image,0,0);
    return markerOffset(ctx.getImageData(0,0,size,size).data,size);
  }).catch(()=>{offsets.delete(url);return {x:0,y:0}});
  if(offsets.size>=24)offsets.delete(Array.from(offsets.keys())[0]);
  offsets.set(url,pending);
  return pending;
}
