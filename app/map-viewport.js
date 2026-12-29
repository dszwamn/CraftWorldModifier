// Coordinates, drawing and pointer hit tests use the same fitted, square grid.
window.CTWMapViewport=function({state,view,data,active,blocks,select,sample,paintRoom,pins,edit,readScenery,onSceneDraw}) {
  const EMPTY=65535, clamp=(v,a,b)=>Math.min(b,Math.max(a,v));
  const q=s=>document.querySelector(s);
  let cached=null, observed=null, raf=0,hover=null;
  const observer=new ResizeObserver(()=>queue());
  function queue(){
    if(raf||!active())return;
    raf=requestAnimationFrame(()=>{raf=0;if(active())draw();});
  }
  function fit(d,w,h,mini=false) {
    const z=mini?1:state.mapZoom/100;
    const size=Math.min(w/d.width,h/d.height)*z;
    const width=size*d.width,height=size*d.height;
    const x=(w-width)*.5+(mini?0:(state.panX||0)*width/z);
    const y=(h-height)*.5+(mini?0:(state.panY||0)*height/z);
    return {size,x,y,width,height,z};
  }
  function at(e,c,clip=false){
    const d=data();
    if(!d||!c)return null;
    const r=c.getBoundingClientRect(), f=fit(d,r.width,r.height,c.id==='mini-canvas');
    if(!f.size)return null;
    const col=Math.floor((e.clientX-r.left-f.x)/f.size),row=Math.floor((e.clientY-r.top-f.y)/f.size);
    if(clip)return {col:clamp(col,0,d.width-1),row:clamp(row,0,d.height-1)};
    return col>=0&&row>=0&&col<d.width&&row<d.height?{col,row}:null;
  }
  function pan(drag,dx,dy){
    const r=drag.canvas.getBoundingClientRect(),f=fit(data(),r.width,r.height),limit=f.z/2;
    state.panX=clamp(drag.panX+dx*f.z/f.width,-limit,limit);
    state.panY=clamp(drag.panY+dy*f.z/f.height,-limit,limit);
    clearHover();queue();
  }
  function zoom(change,cursor){
    const d=data(),c=q('#map-canvas');
    if(!c||!d)return;
    const r=c.getBoundingClientRect(),f=fit(d,r.width,r.height),now=state.mapZoom;
    const target=clamp(change,50,1600),diff=target/100-f.z;
    if(cursor){
      const col=clamp((cursor.clientX-r.left-f.x)/f.width,0,1);
      const row=clamp((cursor.clientY-r.top-f.y)/f.height,0,1);
      state.panX=(state.panX||0)+(.5-col)*diff;
      state.panY=(state.panY||0)+(.5-row)*diff;
    }else{
      state.panX=(state.panX||0)*target/now;
      state.panY=(state.panY||0)*target/now;
    }
    state.mapZoom=target;
    state.panX=clamp(state.panX,-target/200,target/200);
    state.panY=clamp(state.panY,-target/200,target/200);
    q('#zoom-label').textContent=target+'%';
    clearHover();queue();
  }
  const step=(dir,button=false)=>{
    const s=state.mapZoom;
    const amount=s>=800?200:s>=400?100:s>=200?50:button?25:10;
    return s+amount*dir;
  };
  const innerAt=(d,i,layer)=>layer==='w2'||d.front[i]===EMPTY;
  const idAt=(d,i,layer)=>innerAt(d,i,layer)?d.w2[i]:d.front[i];
  const levelAt=(d,i)=>d.water?.[i]&31;
  const innerAlpha=.54;
  function terrain(ctx,colors,id,img,dim,x,y,w,h){
    // Darken solid walls against the same base at all scales. Cutouts must
    // retain their holes, so let the sky show through those instead.
    if(dim){
      if(!img?.cutout){ctx.fillStyle='#09121a';ctx.fillRect(x,y,w,h);}
      ctx.globalAlpha=innerAlpha;
    }
    if(img)ctx.drawImage(img,x,y,w,h);
    else{
      if(!colors.has(id))colors.set(id,blocks.color(id));
      ctx.fillStyle=colors.get(id);ctx.fillRect(x,y,w,h);
    }
    if(dim)ctx.globalAlpha=1;
  }
  // A single overview pixel encodes volume in its tint. Larger cells use
  // actual bottom-aligned water height, even with terrain textures disabled.
  const depth=Array.from({length:32},(_,n)=>'hsl('+(186+n*.8)+' 78% '+(68-n*1.05)+'%)');
  const tint=Array.from({length:32},(_,n)=>'rgba(60,184,246,'+(.35+n*.014)+')');
  function overview(d,layer,fog){
    if(cached?.data===d&&cached.rev===blocks.revision()&&cached.layer===layer&&cached.fog===fog)
      return cached.canvas;
    const plane=document.createElement('canvas');
    plane.width=d.width;plane.height=d.height;
    const ctx=plane.getContext('2d'),colors=new Map();
    const waterOnly=layer==='water';
    let hasWater=false;
    for(let i=0;i<d.cells;i++){
      const x=i%d.width,y=(i/d.width)|0;
      if(fog&&!d.explored[i]){
        ctx.fillStyle='#101b22';ctx.fillRect(x,y,1,1);
        continue;
      }
      if(!waterOnly){
        const id=idAt(d,i,layer);
        if(id!==EMPTY)terrain(ctx,colors,id,null,layer!=='w2'&&innerAt(d,i,layer),x,y,1,1);
      }
      const n=layer==='w2'?0:levelAt(d,i);
      if(n){
        hasWater=true;
        ctx.fillStyle=waterOnly?depth[n]:tint[n];
        ctx.fillRect(x,y,1,1);
      }
    }
    cached={canvas:plane,data:d,layer,fog,hasWater,rev:blocks.revision()};
    return plane;
  }
  // A view-only snapshot belongs to one map instance. A late reply may not
  // mark another slot and no pointer becomes a selectable edit target.
  let scenery=null, caveMap=null;
  const objectLayer=()=>view.objects===true && (view.layer==='both'||view.layer==='front');
  function requestObjects(d){
    if(!objectLayer() || !readScenery || scenery?.map===d || !d.world_session || !d.signature)return;
    const snap=scenery={map:d,rows:[],cells:new Map(),hit:new Map()};
    const setting=q('#map-objects');
    if(setting)setting.title='正在读取本局独立物件';
    Promise.resolve().then(readScenery).then(r=>{
      if(scenery!==snap || data()!==d)return;
      if(!r?.ok || r.pid!==d.pid || r.signature!==d.signature || r.world_session!==d.world_session ||
         !Array.isArray(r.objects))throw Error('snapshot');
      const unitW=Number(d.world_width)/d.width || 60,unitH=Number(d.world_height)/d.height || 60;
      for(const o of r.objects){
        if(!Number.isInteger(o?.col)||!Number.isInteger(o.row)||o.col<0||o.row<0||
          o.col>=d.width||o.row>=d.height||typeof o.id!=='string'||!/^[-a-z0-9_ ]{1,96}$/i.test(o.id))continue;
        const i=d.width*o.row+o.col;
        const a={col:o.col,row:o.row,i,id:o.id.toLowerCase(),name:String(o.name||o.id).slice(0,76),
          width:clamp(Number(o.world_width)/unitW||1,1,5),height:clamp(Number(o.world_height)/unitH||1,1,5)};
        a.art='@object_'+a.id;
        if(a.id==='lighthouse'){
          const code=o.tower;
          if(o.stage_basis==='save'&&Number.isInteger(code)&&code>=0&&code<32&&(!(code&8)||(code&7)===7)){
            a.art='@tower_'+code;
            const n=(code&1)+((code>>1)&1)+((code>>2)&1);
            const stage=code&8?'已点亮':n===0?'废墟':n===3?'已修复':'修复 '+n+'/3';
            a.name+='（存档 · '+stage+(o.region_known===false?' · 地貌示意':'')+'）';
          }else a.name+='（外观示意）';
        }else if(a.id==='dragon_egg'){
          if(o.stage_basis==='save'&&o.egg_stage===3){
            a.art='@egg_3';
            a.name+='（存档 · 裂纹）';
          }else a.name+='（外观示意）';
        }else if(a.id==='portal'){
          const mask=o.gate_parts;
          if(o.stage_basis==='save'&&Number.isInteger(mask)&&mask>=0&&mask<=31){
            a.art='@gate_'+mask;
            const n=mask.toString(2).split('1').length-1;
            a.name+='（存档 · '+(n?'已装 '+n+'/5':'仅底座')+'）';
          }else a.name+='（外观示意）';
        }else if(a.id==='tf_dwarf_portal'||a.id==='tf_elf_portal'){
          a.name+='（粒子示意）';
        }else if(['portal_shard','octopus_nest','dig_machine_crystal','cave_goblins_camp'].includes(a.id)){
          a.name+='（外观示意）';
        }
        if(!snap.cells.has(i))snap.cells.set(i,[]);
        snap.cells.get(i).push(a);snap.rows.push(a);
      }
      if(setting)setting.title='本局 '+snap.rows.length+' 个独立物件，放大显示图片，悬停查看名称';
      if(active())queue();
    }).catch(()=>{if(scenery===snap&&setting)setting.title='物件暂未读到，可关闭再开启重试';});
  }
  // Work in cells until the final draw so size, fog clipping and hover
  // stay on the same grid at any zoom and on high-DPI displays.
  function bounds(pic,a,d){
    const ratio=pic.naturalWidth/pic.naturalHeight,unit=d.world_width/d.width||60;
    let w,h,left,top;
    if(pic.home){
      w=352*.55/unit;h=w/ratio;
    }else if(pic.model){
      w=pic.size[0]/unit;h=pic.size[1]/(d.world_height/d.height||60);
      const scale=Math.min(1,24/Math.max(w,h));
      w*=scale;h*=scale;
    }else{
      const scale=a.id==='scroll_chest'?1.2:a.id==='parcel'?0.7:1;
      const wide=pic.icon?1.2:a.width*scale,tall=pic.icon?1.2:a.height*scale;
      w=Math.min(wide,tall*ratio);h=w/ratio;
    }
    const down=pic.home||pic.down||(pic.model&&pic.pivot[1]>.87);
    // The original setup origin may be off centre on an asymmetric rig.
    left=a.col+.5-w*(pic.model?pic.pivot[0]:.5);
    top=down?a.row+1-h:a.row+.5-h*(pic.model?pic.pivot[1]:.5);
    return {left,top,w,h};
  }
  function paintActor(ctx,d,a,pic,s){
    const {left,top,w,h}=bounds(pic,a,d);
    const x0=Math.max(0,Math.floor(left)),x1=Math.min(d.width,Math.ceil(left+w));
    const y0=Math.max(0,Math.floor(top)),y1=Math.min(d.height,Math.ceil(top+h));
    let hidden=false;
    // Keep the actual footprint. A boundary should hide only the unseen
    // pieces, not shrink the entire building into a single block.
    for(let y=y0;y<y1;y++)for(let x=x0;x<x1;x++){
      const i=y*d.width+x;
      if(view.fog&&!d.explored[i]){hidden=true;continue;}
      if(i===a.i)continue;
      if(!scenery.hit.has(i))scenery.hit.set(i,[]);
      const list=scenery.hit.get(i);
      if(list.length<4)list.push(a);
    }
    if(hidden){
      ctx.save();ctx.beginPath();
      for(let y=y0;y<y1;y++){
        let start=-1;
        for(let x=x0;x<=x1;x++){
          if(x<x1&&d.explored[y*d.width+x]){if(start<0)start=x;}
          else if(start>=0){ctx.rect(start*s,y*s,(x-start)*s,s);start=-1;}
        }
      }
      ctx.clip();
    }
    ctx.drawImage(pic,left*s,top*s,w*s,h*s);
    if(hidden)ctx.restore();
  }
  function drawObjects(ctx,d,f,k){
    if(!objectLayer() || scenery?.map!==d)return;
    const s=f.size,detail=s/k>=6 && view.texture!==false;
    const images=new Map();
    scenery.hit.clear();
    ctx.save();
    ctx.beginPath();ctx.rect(0,0,f.width,f.height);ctx.clip();ctx.imageSmoothingEnabled=true;
    for(const [i,group] of scenery.cells){
      if(view.fog&&!d.explored[i])continue;
      const a=group.find(o=>o.id==='home') || group[0],x=(a.col+.5)*s,y=(a.row+.5)*s;
      if(x+f.x < -24*s || y+f.y < -24*s || x+f.x>ctx.canvas.width+24*s || y+f.y>ctx.canvas.height+24*s)continue;
      let painted=false;
      for(const item of group){
        if(!detail&&!(view.texture!==false&&s/k>=1.75&&(Math.max(item.width,item.height)>=2.5||item.id==='home')))continue;
        if(!images.has(item.art))images.set(item.art,blocks.scenic?.(item.art));
        const pic=images.get(item.art);
        if(!pic)continue;
        paintActor(ctx,d,item,pic,s);
        painted=true;
      }
      if(!painted){
        const r=Math.min(s*.45,clamp(s*.31,2*k,6*k));
        ctx.beginPath();ctx.moveTo(x,y-r);ctx.lineTo(x+r,y);ctx.lineTo(x,y+r);ctx.lineTo(x-r,y);ctx.closePath();
        ctx.fillStyle='#9ee7fd';ctx.fill();ctx.strokeStyle='#112d38';ctx.lineWidth=k;ctx.stroke();
      }
      if(group.length>1&&s/k>=17){
        ctx.fillStyle='#091a24';ctx.beginPath();ctx.arc(x+s*.32,y-s*.32,6*k,0,Math.PI*2);ctx.fill();
        ctx.textAlign='center';ctx.fillStyle='#c8f1ff';ctx.font='bold '+10*k+'px sans-serif';
        ctx.fillText(String(group.length),x+s*.32,y-s*.32+3*k);
      }
    }
    ctx.restore();
  }
  // The field called bg is a flag word. Derive a decorative backdrop only
  // for double-empty spaces disconnected from the open sky. No game data
  // is changed, and neither selection nor the actual two layers use it.
  function enclosed(d){
    if(caveMap?.data===d)return caveMap.mask;
    const n=d.width*d.height,w=d.width,mask=new Uint8Array(n),todo=new Int32Array(n);
    let head=0,tail=0;
    for(let i=0;i<n;i++)if(d.front[i]===EMPTY && d.w2[i]===EMPTY)mask[i]=1;
    const visit=i=>{if(mask[i]){mask[i]=0;todo[tail++]=i;}};
    for(let x=0;x<w;x++)visit(x);
    while(head<tail){
      const i=todo[head++];
      if(i%w)visit(i-1);
      if((i+1)%w)visit(i+1);
      if(i>=w)visit(i-w);
      if(i+w<n)visit(i+w);
    }
    caveMap={data:d,mask};return mask;
  }
  function sceneryBackground(ctx,d,f,width,height,fog){
    const s=f.size,sky=blocks.scenic('@scene_sky'),mask=enclosed(d);
    ctx.save();
    if(sky){
      ctx.globalAlpha=.32;ctx.imageSmoothingEnabled=true;
      ctx.drawImage(sky,0,0,f.width,Math.round(f.height*.55));
    }
    ctx.globalAlpha=1;
    const startX=Math.max(0,Math.floor(-f.x/s)),endX=Math.min(d.width,Math.ceil((width-f.x)/s));
    const startY=Math.max(0,Math.floor(-f.y/s)),endY=Math.min(d.height,Math.ceil((height-f.y)/s));
    const rocks=new Map();
    for(let y=startY;y<endY;y++)for(let x=startX;x<endX;x++){
      const i=y*d.width+x;
      if(!mask[i] || (fog&&!d.explored[i]))continue;
      const key=1+((x>>2)+3*(y>>2))%4;
      if(!rocks.has(key))rocks.set(key,blocks.scenic('@scene_cave'+key));
      const rock=rocks.get(key);
      if(!rock)continue;
      const a=Math.round(x*s+f.x)-f.x,b=Math.round(y*s+f.y)-f.y;
      const w=Math.round((x+1)*s+f.x)-f.x-a,h=Math.round((y+1)*s+f.y)-f.y-b;
      const crop=rock.naturalWidth/4;
      ctx.drawImage(rock,(x%4)*crop,(y%4)*crop,crop,crop,a,b,w,h);
      ctx.fillStyle='rgba(9,20,29,.42)';ctx.fillRect(a,b,w,h);
    }
    ctx.restore();
  }
  function base(ctx,d,f,layer,fog,width,height,scale,live=false){
    ctx.save();
    ctx.translate(f.x,f.y);
    ctx.beginPath();ctx.rect(0,0,f.width,f.height);ctx.clip();
    const sky=ctx.createLinearGradient(0,0,0,f.height);
    sky.addColorStop(0,'#24475c');sky.addColorStop(.28,'#325362');
    sky.addColorStop(.44,'#22323b');sky.addColorStop(1,'#11181f');
    ctx.fillStyle=sky;ctx.fillRect(0,0,f.width,f.height);
    const size=f.size,cssSize=size/scale,waterOnly=layer==='water';
    const detail=cssSize>=7,texture=detail&&view.texture!==false&&!waterOnly;
    if(live && texture && blocks.scenic && layer==='both')sceneryBackground(ctx,d,f,width,height,fog);
    if(!detail){
      ctx.imageSmoothingEnabled=size<1;
      ctx.drawImage(overview(d,layer,fog),0,0,f.width,f.height);
    }
    if(detail||(size>=2&&cached.hasWater)){
      const minC=Math.max(0,Math.floor(-f.x/size)),maxC=Math.min(d.width,Math.ceil((width-f.x)/size));
      const minR=Math.max(0,Math.floor(-f.y/size)),maxR=Math.min(d.height,Math.ceil((height-f.y)/size));
      const images=new Map(),colors=new Map();
      ctx.imageSmoothingEnabled=cssSize<20;
      function imageFor(key){
        if(!texture)return;
        if(!images.has(key))images.set(key,typeof key==='number'?blocks.request(key):blocks.water?.(key));
        return images.get(key);
      }
      const numbers=waterOnly&&cssSize>=22;
      if(numbers){
        ctx.font='bold '+Math.min(15*scale,size*.49)+'px sans-serif';
        ctx.textAlign='center';ctx.textBaseline='middle';
        ctx.strokeStyle='#09263e';ctx.lineWidth=2.5*scale;
      }
      function liquid(i,n,x,y,w,h){
        const fill=n===31?h:clamp(Math.round(h*n/31),1,Math.max(1,h-1));
        const top=y+h-fill,above=i-d.width;
        const surface=n<31||above<0||(fog&&!d.explored[above])||!levelAt(d,above);
        if(waterOnly){
          ctx.fillStyle=depth[n];ctx.fillRect(x,top,w,fill);
          if(numbers){
            const text=String(n),cx=x+w/2,cy=y+h/2;
            ctx.strokeText(text,cx,cy);ctx.fillStyle='#fff';ctx.fillText(text,cx,cy);
          }
          return;
        }
        // The game's lv1..5 are translucent 60x10 strips, not full cells.
        // Keep their alpha and fit the 100x22 crest inside the filled area.
        const body=imageFor('lv'+Math.ceil(n*5/31));
        const bg=imageFor(surface?'gradient':'full');
        if(bg){
          ctx.globalAlpha=.38;ctx.drawImage(bg,x,top,w,fill);ctx.globalAlpha=1;
        }
        if(body)ctx.drawImage(body,x,top,w,fill);
        else{ctx.fillStyle=tint[n];ctx.fillRect(x,top,w,fill);}
        if(surface){
          const crest=imageFor('surface');
          if(crest)ctx.drawImage(crest,x,top,w,Math.min(fill,Math.max(1,Math.round(h*.22))));
          else{ctx.fillStyle='rgba(164,235,255,.73)';ctx.fillRect(x,top,w,1);}
        }
      }
      for(let row=minR;row<maxR;row++){
        const y=Math.round(row*size+f.y)-f.y,h=Math.round((row+1)*size+f.y)-f.y-y;
        for(let col=minC;col<maxC;col++){
          const i=row*d.width+col,n=layer==='w2'?0:levelAt(d,i);
          // Below texture scale only wet cells need more than one overview pixel.
          if(!detail&&!n)continue;
          const x=Math.round(col*size+f.x)-f.x,w=Math.round((col+1)*size+f.x)-f.x-x;
          if(fog&&!d.explored[i]){
            if(detail){ctx.fillStyle='#101b22';ctx.fillRect(x,y,w,h);}
            continue;
          }
          if(!detail){ctx.fillStyle=sky;ctx.fillRect(x,y,w,h);}
          // Compose once on sky. A translucent foreground shows the inner
          // wall only in combined mode, never its own opaque swatch.
          if(!waterOnly){
            const id=idAt(d,i,layer);
            if(id!==EMPTY){
              const img=imageFor(id),inner=innerAt(d,i,layer);
              if(layer==='both'&&!inner&&img?.cutout&&d.w2[i]!==EMPTY){
                const behind=d.w2[i];
                terrain(ctx,colors,behind,imageFor(behind),true,x,y,w,h);
              }
              terrain(ctx,colors,id,img,inner&&layer!=='w2',x,y,w,h);
            }
          }
          if(n)liquid(i,n,x,y,w,h);
        }
      }
    }
    if(size/scale>=18){
      ctx.lineWidth=1;ctx.strokeStyle='#10181d58';ctx.beginPath();
      for(let i=0;i<=d.width;i++){ctx.moveTo(i*size,0);ctx.lineTo(i*size,f.height);}
      for(let i=0;i<=d.height;i++){ctx.moveTo(0,i*size);ctx.lineTo(f.width,i*size);}
      ctx.stroke();
    }
    ctx.restore();
  }
  function overlay(ctx,d,f,k){
    const s=f.size;
    ctx.save();ctx.translate(f.x,f.y);
    drawObjects(ctx,d,f,k);
    paintRoom(ctx,s,s);
    for(const marker of (view.workers&&d.dwarves||[])){
      const x=(marker.col+.5)*s,y=(marker.row+.5)*s;
      ctx.beginPath();ctx.arc(x,y,clamp(s*.59,2.5*k,5*k),0,Math.PI*2);
      ctx.fillStyle='#ffd16a';ctx.fill();ctx.strokeStyle='#342311';ctx.lineWidth=k;ctx.stroke();
    }
    for(const pin of pins()||[]){
      if(pin.col<0||pin.row<0||pin.col>=d.width||pin.row>=d.height)continue;
      const x=(pin.col+.5)*s,y=(pin.row+.5)*s;
      ctx.beginPath();ctx.moveTo(x,y-7*k);ctx.lineTo(x+6*k,y);ctx.lineTo(x,y+7*k);ctx.lineTo(x-6*k,y);
      ctx.closePath();ctx.fillStyle='#6ae8de';ctx.fill();ctx.strokeStyle='#14252a';ctx.lineWidth=1.4*k;ctx.stroke();
    }
    const a=view.drag?.draft!==undefined?view.drag.draft:view.area;
    if(a?.runs)window.CTWMapSelection.outline(ctx,a,s,k);
    else if(a){
      const x=a.left*s,y=a.top*s,w=(a.right-a.left+1)*s,h=(a.bottom-a.top+1)*s;
      ctx.fillStyle='#ffca522e';ctx.fillRect(x,y,w,h);
      ctx.lineWidth=3*k;ctx.strokeStyle='#402918';ctx.strokeRect(x,y,w,h);
      ctx.lineWidth=1.65*k;ctx.strokeStyle='#ffda80';ctx.strokeRect(x,y,w,h);
      if(w<10*k&&h<10*k){ctx.beginPath();ctx.arc(x+w/2,y+h/2,8*k,0,Math.PI*2);ctx.stroke();}
    }
    ctx.restore();
  }
  function draw(){
    const c=q('#map-canvas'),d=data();
    if(!c||!active())return;
    if(observed!==c){
      observer.disconnect();observer.observe(c);observed=c;hover=null;
    }
    const r=c.getBoundingClientRect();
    if(!r.width||!r.height)return;
    const k=Math.min(2,Math.max(1,window.devicePixelRatio||1),3072/r.width,2160/r.height);
    const w=Math.round(r.width*k),h=Math.round(r.height*k);
    if(!w||!h)return;
    if(c.width!==w||c.height!==h){c.width=w;c.height=h;}
    const ctx=c.getContext('2d'),mini=q('#mini-canvas');
    ctx.clearRect(0,0,w,h);
    if(!d||!d.ok){if(mini)mini.parentElement.hidden=true;return;}
    const f=fit(d,w,h);
    requestObjects(d);
    base(ctx,d,f,view.layer,view.fog,w,h,k,true);overlay(ctx,d,f,k);
    if(mini){
      const show=state.mapZoom>110 && r.width>460 && r.height>240;
      mini.parentElement.hidden=!show;
      if(show){
        const m=mini.getContext('2d'),v=fit(d,mini.width,mini.height,true);
        m.clearRect(0,0,mini.width,mini.height);
        m.imageSmoothingEnabled=v.size<1;
        m.drawImage(overview(d,view.layer,view.fog),v.x,v.y,v.width,v.height);
        m.strokeStyle='#ffda80';m.lineWidth=3;
        const left=clamp(-f.x/f.width,0,1),top=clamp(-f.y/f.height,0,1);
        const right=clamp((w-f.x)/f.width,0,1),bottom=clamp((h-f.y)/f.height,0,1);
        m.strokeRect(v.x+left*v.width,v.y+top*v.height,(right-left)*v.width,(bottom-top)*v.height);
      }
    }
    const mode=q('.mw-mouse-help');
    if(mode)mode.textContent=state.mapTool==='select'?'左键框选 · 右键拖动平移'+(edit()?' · 右击取样':''):view.layer==='water'?'水位 0–31 · 悬停看水量'
        :view.texture!==false&&f.size/k<7
        ?'放大看材质'+(edit()?' · 右键取样':' · 滚轮缩放')
        :edit()?'单击选格 · 右键取样':'滚轮缩放 · 单击选格';
    onSceneDraw?.();
    if(hover)showHover(hover);
  }
  function clearHover(){
    hover=null;
    const label=q('.mw-hover');
    if(label)label.hidden=true;
  }
  window.addEventListener('wheel',e=>{
    if(e.target.id!=='map-canvas'||!active())return;
    e.preventDefault();e.stopImmediatePropagation();
    if(!view.drag)zoom(step(e.deltaY<0?1:-1),e);
  },{capture:true,passive:false});
  window.addEventListener('pointerout',e=>{if(e.target.id==='map-canvas')clearHover();},true);
  function showHover(e){
    if(e.target.id!=='map-canvas'||!active()||view.drag)return;
    const p=at(e,e.target),d=data();
    if(!p||!d)return clearHover();
    const label=q('.mw-hover'),i=p.row*d.width+p.col;
    if(!label)return;
    const layer=view.layer,n=levelAt(d,i),water='水位 '+n+'/31';
    let title='未探索';
    if(!view.fog||d.explored[i]){
      if(layer==='water')title=water;
      else{
        const id=idAt(d,i,layer),inner=innerAt(d,i,layer);
        title=id===EMPTY?'空':(inner?'内层 ':'前景 ')+blocks.label(id);
        if(layer==='both'&&!inner&&d.w2[i]!==EMPTY)title+=' · 内层 '+blocks.label(d.w2[i]);
        if(layer!=='w2'&&n)title=(id===EMPTY?'':title+' · ')+water;
      }
    }
    if(objectLayer()&&scenery?.map===d&&(!view.fog||d.explored[i])){
      const group=[...(scenery.cells.get(i)||[]),...(scenery.hit.get(i)||[])];
      if(group.length)title+=' · '+group.slice(0,3).map(o=>o.name).join('、')+(group.length>3?' 等 '+group.length+' 件':'');
    }
    const text=p.col+', '+p.row+'  ·  '+title;
    if(label.textContent!==text)label.textContent=text;
    label.hidden=false;
    hover={target:e.target,clientX:e.clientX,clientY:e.clientY};
    const r=e.target.getBoundingClientRect();
    label.style.left=clamp(e.clientX-r.left+14,4,r.width-label.offsetWidth-4)+'px';
    label.style.top=clamp(e.clientY-r.top+19,4,r.height-label.offsetHeight-4)+'px';
  }
  window.addEventListener('pointermove',showHover,true);
  window.addEventListener('contextmenu',e=>{
    if(e.target.id!=='map-canvas'||!active())return;
    e.preventDefault();e.stopImmediatePropagation();
    // In selection mode the menu event can precede pointerup. Only the
    // completed gesture can decide whether this was a sample or a pan.
    if(state.mapTool!=='select'&&!view.drag?.right)sampleAt(e,e.target);
  },true);
  function sampleAt(e,canvas){
    const p=at(e,canvas),d=data();
    if(!p||!d||!active())return;
    const cell=p.row*d.width+p.col;
    if(view.fog&&!d.explored[cell])return;
    sample(idAt(d,cell,view.layer));
  }
  window.addEventListener('keydown',e=>{
    if(!active()||e.altKey||e.metaKey||e.ctrlKey||q('.dialog-overlay'))return;
    const key=e.key;
    if(key==='Escape'&&q('.map-workspace.mw-focus')){q('[data-map-expand]').click();return;}
    const step={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowDown:[0,1],ArrowUp:[0,-1]}[key];
    if(e.target.id!=='map-canvas'||!step||!data())return;
    e.preventDefault();e.stopImmediatePropagation();
    const d=data(),p=state.mapCell||{col:Math.floor(d.width/2),row:Math.floor(d.height/2)};
    const next={col:clamp(p.col+step[0],0,d.width-1),row:clamp(p.row+step[1],0,d.height-1)};
    select(next,next,state.mapZoom>100);
  },true);
  window.addEventListener('click',e=>{
    if(!active())return;
    const b=e.target.closest('[data-action="zoom-in"],[data-action="zoom-out"],[data-action="fit-map"],[data-map-expand],#mini-canvas');
    if(!b||!b.closest('.map-workspace'))return;
    e.preventDefault();e.stopImmediatePropagation();
    if(b.hasAttribute('data-map-expand')){
      const on=b.closest('.map-workspace').classList.toggle('mw-focus');
      b.setAttribute('aria-pressed',String(on));b.title=on?'退出展开 (Esc)':'展开地图';
      b.setAttribute('aria-label',b.title);queue();return;
    }
    if(b.id==='mini-canvas'){
      const p=at(e,b),d=data();
      if(!p||!d)return;
      state.panX=(.5-(p.col+.5)/d.width)*state.mapZoom/100;
      state.panY=(.5-(p.row+.5)/d.height)*state.mapZoom/100;
      draw();return;
    }
    if(b.dataset.action==='fit-map'){
      state.panX=state.panY=0;state.mapZoom=100;q('#zoom-label').textContent='100%';draw();
    }else zoom(step(b.dataset.action==='zoom-in'?1:-1,true));
  },true);
  function reset(){
    scenery=caveMap=null;hover=null;observed=null;cached=null;observer.disconnect();
    if(raf)cancelAnimationFrame(raf);raf=0;
  }
  // The placement dialog owns its camera. Reuse the exact texture, inner-wall
  // and water rendering without changing the main map selection or pan.
  function previewTerrain(ctx,d,{left,top,s,w,h}){
    base(ctx,d,{x:-left*s,y:-top*s,size:s,width:d.width*s,height:d.height*s},'both',false,w,h,1);
  }
  // Sprite coverage is only a discovery hint. Actual removal is always
  // by one freshly checked object at its registered anchor, never by pixels.
  function objectsIn(area,selection){
    const d=data();
    if(!area||!d||!objectLayer()||scenery?.map!==d)return [];
    if(selection.size(area)===1){
      const i=area.top*d.width+area.left;
      if(view.fog&&!d.explored[i])return [];
      return [...new Set([...(scenery.cells.get(i)||[]),...(view.texture!==false?(scenery.hit.get(i)||[]):[])])];
    }
    return scenery.rows.filter(o=>(!view.fog||d.explored[o.i])&&selection.contains(area,o));
  }
  return {at,pan,draw,queue,overview,reset,previewTerrain,sampleAt,objectsIn,refreshObjects(){scenery=caveMap=null;}};
};
