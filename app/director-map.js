// A separate camera for the director. It never changes the map editor's selection or zoom.
window.CTWDirectorMap=function({canvas,grid,terrain,mapPalette,mapViewport,onPick,prefix='director',overlay=null}) {
  const stage=canvas.parentElement, panel=stage.closest('.director-map-panel,.wx-map,.cf-map');
  const field=id=>panel.querySelector('#'+prefix+'-'+id);
  const {width:cols,height:rows}=grid, ctx=canvas.getContext('2d');
  const clamp=(n,min,max)=>Math.max(min,Math.min(max,n));
  const events=new AbortController();
  const listen=(node,name,handler,options={})=>node.addEventListener(name,handler,{...options,signal:events.signal});
  let points=[], moving=-1, zoom=1, cx=cols/2, cy=rows/2, view=null;
  let drag=null, suppressClick=false, cursor=null, frame=0, paletteTimer=0, plane=null;
  const terrainLabel=field('terrain'), hover=field('hover');
  const minus=field('zoom-out'), plus=field('zoom-in'), fit=field('fit');
  const gridSize=10;

  // The overview already composites foreground, inner blocks and water. Its
  // catalog can arrive after the first frame, even on a cold visit to this tab.
  function waitForPalette() {
    if(!canvas.isConnected || events.signal.aborted)return;
    if(mapPalette.source()==='loading') {
      paletteTimer=setTimeout(waitForPalette,150);
      return;
    }
    plane=mapViewport.overview(terrain,'both',false);
    draw();
  }
  function silhouette() {
    const layer=document.createElement('canvas');
    layer.width=cols;layer.height=rows;
    const pen=layer.getContext('2d');
    for(let y=0;y<rows;y++)for(let x=0;x<cols;x++) {
      if(grid.rows[y][x]!=='1')continue;
      pen.fillStyle=grid.surface_rows[x]===y-1?'#82b596':'#526763';
      pen.fillRect(x,y,1,1);
    }
    return layer;
  }
  if(terrain) {
    mapPalette.update(terrain);
    plane=mapViewport.overview(terrain,'both',false);
    if(mapPalette.source()==='loading')waitForPalette();
    terrainLabel.textContent='本局地图 · 前景、内层和水位';
  } else {
    plane=silhouette();
    terrainLabel.textContent='仅地形轮廓 · 彩图未匹配，请重新预览';
  }
  terrainLabel.toggleAttribute('data-fallback',!terrain);

  // At 100% the canvas itself fits the map, excluding all letterboxing.
  // Larger zooms crop to a bounded screen canvas rather than a world-sized bitmap.
  function unit(){return Math.min(stage.clientWidth/cols,stage.clientHeight/rows);}
  function limit(){return Math.max(2,Math.ceil(48/unit()));}
  function layout() {
    const base=unit();
    if(!base)return;
    zoom=clamp(zoom,1,limit());
    const size=base*zoom;
    const width=Math.min(stage.clientWidth,cols*size), height=Math.min(stage.clientHeight,rows*size);
    const halfX=Math.min(cols/2,width/(2*size)), halfY=Math.min(rows/2,height/(2*size));
    cx=clamp(cx,halfX,cols-halfX);cy=clamp(cy,halfY,rows-halfY);
    view={width,height,size,left:cx-halfX,top:cy-halfY};
    canvas.style.width=width+'px';canvas.style.height=height+'px';
    const ratio=Math.min(2,window.devicePixelRatio||1);
    const w=Math.max(1,Math.round(width*ratio)), h=Math.max(1,Math.round(height*ratio));
    if(canvas.width!==w || canvas.height!==h){canvas.width=w;canvas.height=h;}
    field('zoom').textContent=Math.round(zoom*100)+'%';
    minus.disabled=fit.disabled=zoom<=1;
    plus.disabled=zoom>=limit();
    draw();
  }
  function position(e) {
    if(!view || !e)return null;
    const r=canvas.getBoundingClientRect();
    const fx=(e.clientX-r.left)/r.width, fy=(e.clientY-r.top)/r.height;
    if(!(fx>=0 && fx<1 && fy>=0 && fy<1))return null;
    return [view.left+fx*view.width/view.size,view.top+fy*view.height/view.size];
  }
  const radius=size=>clamp(size*.43,7,12);
  function hit(e) {
    const pos=position(e);
    if(!pos)return null;
    const [x,y]=pos, cell=[Math.floor(x),Math.floor(y)];
    if(cell[0]>=cols || cell[1]>=rows)return null;
    // A small-scale number may cover several cells. Only snap inside the
    // visible disc. At grid scale every square, even a neighbor, is selectable.
    if(!overlay && view.size<gridSize && moving<0) {
      let best=radius(view.size), close=null;
      for(const point of points) {
        const d=Math.hypot(point[0]+.5-x,point[1]+.5-y)*view.size;
        if(d<best){best=d;close=point;}
      }
      if(close)return close.slice();
    }
    return cell;
  }
  function describe(cell) {
    if(!cell)return '滚轮缩放 · 拖动平移 · '+(view.size>=gridSize?'逐格点选':'放大看格线');
    const [x,y]=cell,i=y*cols+x, at=points.findIndex(p=>p[0]===x && p[1]===y);
    let text='地图格 ('+x+', '+y+')';
    if(at>=0)text+=' · 落点 '+(at+1);
    if(terrain) {
      const id=terrain.front[i], water=terrain.water[i]&31;
      text+=' · '+(id===65535?'空格':mapPalette.label(id));
      if(id===65535 && terrain.w2[i]!==65535)text+=' · 内层 '+mapPalette.label(terrain.w2[i]);
      if(water)text+=' · 水位 '+water+'/31';
    }
    return text;
  }
  function draw() {
    if(!view)return;
    const {width,height,left,top,size}=view;
    ctx.setTransform(canvas.width/width,0,0,canvas.height/height,0,0);
    const sky=ctx.createLinearGradient(0,-top*size,0,(rows-top)*size);
    sky.addColorStop(0,'#24475c');sky.addColorStop(.28,'#325362');sky.addColorStop(1,'#11181f');
    ctx.fillStyle=sky;ctx.fillRect(0,0,width,height);
    ctx.imageSmoothingEnabled=size<1;
    ctx.drawImage(plane,-left*size,-top*size,cols*size,rows*size);
    if(size>=gridSize) {
      ctx.beginPath();
      for(let c=Math.ceil(left);c<=left+width/size;c++) {
        const x=(c-left)*size;ctx.moveTo(x,0);ctx.lineTo(x,height);
      }
      for(let r=Math.ceil(top);r<=top+height/size;r++) {
        const y=(r-top)*size;ctx.moveTo(0,y);ctx.lineTo(width,y);
      }
      ctx.strokeStyle='rgba(227,244,255,.28)';ctx.lineWidth=1;ctx.stroke();
    }
    if(overlay){ctx.save();overlay(ctx,view);ctx.restore();}
    const cell=drag?.panned?null:hit(cursor), label=describe(cell);
    if(hover.textContent!==label)hover.title=hover.textContent=label;
    if(cell) {
      const x=(cell[0]-left)*size,y=(cell[1]-top)*size;
      ctx.strokeStyle='#8bffed';ctx.lineWidth=2;
      ctx.strokeRect(x,y,size,size);
    }
    const r=radius(size);
    ctx.textAlign='center';ctx.textBaseline='middle';ctx.font='bold '+clamp(r*1.25,10,14)+'px sans-serif';
    points.forEach(([col,row],i)=>{
      const x=(col+.5-left)*size,y=(row+.5-top)*size;
      if(x<0 || y<0 || x>=width || y>=height)return;
      ctx.beginPath();ctx.arc(x,y,r,0,2*Math.PI);
      ctx.fillStyle=i===moving?'#8bffed':'#fbd08b';ctx.fill();
      ctx.strokeStyle='#46280f';ctx.lineWidth=1.5;ctx.stroke();
      ctx.fillStyle='#17282e';ctx.fillText(String(i+1),x,y,2*r-1);
    });
  }
  function queue() {
    if(!frame)frame=requestAnimationFrame(()=>{frame=0;draw();});
  }
  function scale(factor,e) {
    if(!view || drag)return;
    const next=clamp(zoom*factor,1,limit()), anchor=position(e);
    if(anchor) {
      cx+=(anchor[0]-cx)*(1-zoom/next);
      cy+=(anchor[1]-cy)*(1-zoom/next);
    }
    zoom=next;cursor=e||null;layout();
  }
  listen(minus,'click',()=>scale(1/1.5));
  listen(plus,'click',()=>scale(1.5));
  listen(fit,'click',()=>{zoom=1;cx=cols/2;cy=rows/2;cursor=null;layout();});
  listen(canvas,'wheel',e=>{
    e.preventDefault();e.stopPropagation();
    if(e.deltaY)scale(e.deltaY<0?1.25:1/1.25,e);
  },{passive:false});
  listen(canvas,'pointerdown',e=>{
    if(e.button!==0 || drag || !view || !e.isPrimary)return;
    suppressClick=false;
    drag={id:e.pointerId,x:e.clientX,y:e.clientY,cx,cy,size:view.size,panned:false};
    canvas.setPointerCapture(e.pointerId);
  });
  function pan(e) {
    const dx=e.clientX-drag.x, dy=e.clientY-drag.y;
    if(!drag.panned && Math.hypot(dx,dy)<4)return;
    drag.panned=true;canvas.toggleAttribute('data-dragging',true);
    cx=drag.cx-dx/drag.size;cy=drag.cy-dy/drag.size;
    layout();
  }
  listen(canvas,'pointermove',e=>{
    if(drag && drag.id!==e.pointerId)return;
    cursor=e;
    if(drag)pan(e);else queue();
  });
  function finish(e) {
    if(!drag || drag.id!==e.pointerId)return;
    if(e.type==='pointerup')pan(e);
    suppressClick=drag.panned || e.type!=='pointerup';
    drag=null;canvas.removeAttribute('data-dragging');
    cursor=e.type==='pointerup'?e:null;queue();
  }
  for(const type of ['pointerup','pointercancel','lostpointercapture'])listen(canvas,type,finish);
  listen(canvas,'pointerleave',()=>{cursor=null;queue();});
  listen(canvas,'click',e=>{
    e.preventDefault();e.stopPropagation();
    if(suppressClick || drag){suppressClick=false;return;}
    const cell=hit(e);
    if(cell)onPick(cell);
  });
  const observer=new ResizeObserver(layout);
  field('map-tools').hidden=field('map-status').hidden=canvas.hidden=false;
  field('empty').hidden=true;
  observer.observe(stage);
  layout();
  return {
    update(next,index=-1) {points=next;moving=index;draw();},
    focus([x,y]) {
      cx=x+.5;cy=y+.5;cursor=null;
      zoom=Math.max(zoom,24/unit());layout();
    },
    destroy() {
      events.abort();observer.disconnect();clearTimeout(paletteTimer);
      if(frame)cancelAnimationFrame(frame);
      canvas.removeAttribute('data-dragging');
      canvas.style.removeProperty('width');canvas.style.removeProperty('height');
      field('map-tools').hidden=field('map-status').hidden=true;
    }
  };
};
