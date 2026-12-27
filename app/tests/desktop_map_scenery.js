// Real desktop WebView, local XML and game snapshot. View controls only.
(()=>{
 if(window!==window.top)return;
 const q=s=>document.querySelector(s);
 const result={ok:false,checks:0};
 function check(v,s){if(!v)throw Error(s);result.checks++;}
 async function wait(fn,label){
   const start=performance.now();
   while(!fn()){
     if(performance.now()-start>24000)throw Error(label);
     await new Promise(resolve=>requestAnimationFrame(resolve));
   }
 }
 async function run(){
   await wait(()=>window.CTWLive&&window.navigate,'init');
   const api=window.__TAURI__.core.invoke;
   navigate('map');await CTWLive.refresh();
   await wait(()=>q('#map-canvas')?.lastMap?.ok&&q('#map-objects')?.title.startsWith('本局 '),'scenery');
   const canvas=q('#map-canvas'),d=canvas.lastMap;
   result.version=window.__CTW_LIVE_VERSION;
   const snap=await api('map_scenery',{});
   check(snap.ok&&snap.pid===d.pid&&snap.signature===d.signature&&snap.world_session===d.world_session,'world');
   check(!snap.objects.some(o=>'address' in o||'vtable' in o),'visuals only');
   result.objects=snap.objects.length;
   const home=snap.objects.find(o=>o.id==='home'&&d.explored[o.row*d.width+o.col]);
   const obj=home||snap.objects.filter(o=>d.explored[o.row*d.width+o.col]).sort((a,b)=>Math.abs(a.col-d.width/2)-Math.abs(b.col-d.width/2))[0];
   check(obj,'requires one revealed object');
   const list=[...new Set(snap.objects.map(o=>'@object_'+o.id.toLowerCase()))].slice(0,48);
   const ids=['@scene_sky','@scene_cave1','@scene_cave2','@scene_cave3','@scene_cave4',...list];
   const {tiles}=await api('map_block_tiles',{names:ids});
   const images=new Map(tiles.map(t=>[t.src,t.name]));
   const drawn=new Map();
   let base;
   if(home){
     const art=tiles.find(t=>t.name==='@object_home');
     check(home.name==='主门（主仓库）' && art?.home===true,'normal main gate');
     const level=tiles.find(t=>t.name==='@object_portal');
     if(level)check(level.src!==art.src && snap.objects.find(o=>o.id==='portal').name==='关卡传送门','separate gates');
   }
   check(ids.slice(0,5).every(n=>tiles.some(t=>t.name===n)),'backgrounds '+tiles.map(t=>t.name).join(','));
   const painted=new Set(),original=CanvasRenderingContext2D.prototype.drawImage;
   CanvasRenderingContext2D.prototype.drawImage=function(pic,...args){
     if(this.canvas.id==='map-canvas'&&images.has(pic.src))painted.add(images.get(pic.src));
     if(this.canvas.id==='map-canvas'&&pic.sceneKey){
       const matrix=this.getTransform();
       drawn.set(pic.sceneKey,{draw:args.slice(0,4),size:pic.size,model:pic.model,down:pic.down,x:matrix.e,y:matrix.f});
     }
     if(this.canvas.id==='map-canvas'&&images.get(pic.src)==='@object_home'){
       base={native:pic.home===true,pixels:[pic.naturalWidth,pic.naturalHeight],draw:args.slice(0,4)};
     }
     return original.call(this,pic,...args);
   };
   const r=canvas.getBoundingClientRect(),s=Math.min(r.width/d.width,r.height/d.height);
   const xy={bubbles:true,clientX:r.left+r.width/2+(obj.col+.5-d.width/2)*s,clientY:r.top+r.height/2+(obj.row+.5-d.height/2)*s};
   function move(){canvas.dispatchEvent(new PointerEvent('pointermove',xy));}
   move();
   check(q('.mw-hover').textContent.includes(obj.name),'hovered item '+q('.mw-hover').textContent);
   const on=q('#map-objects');
   on.click();move();
   check(!q('.mw-hover').textContent.includes(obj.name),'hidden');
   on.click();
   await wait(()=>{move();return q('.mw-hover').textContent.includes(obj.name);},'re-enable');
   for(let i=0;i<32&&parseFloat(q('#zoom-label').textContent)*s/100<10;i++)
     canvas.dispatchEvent(new WheelEvent('wheel',{...xy,cancelable:true,deltaY:-90}));
   await wait(()=>painted.has('@object_'+obj.id.toLowerCase())&&painted.has('@scene_sky'),'draw '+obj.id+' '+[...painted].join(','));
   result.visible=[...painted];result.images=tiles.length;
   if(home){
     check(base?.native && base.pixels.join(',')==='128,54','gate preview instead of warehouse');
     check(Math.abs(base.draw[2]/base.draw[3]-128/54)<0.01,'gate aspect');
     result.home=base;
   }
   const layer=q('#map-layer');
   for(const v of ['water','w2','both']){
     layer.value=v;layer.dispatchEvent(new Event('change',{bubbles:true}));move();
     check(on.disabled===(v!=='both'),'layer '+v);
     check(q('.mw-hover').textContent.includes(obj.name)===(v==='both'),'hover '+v);
   }
   const mini=q('#mini-canvas');
   function focus(item){
     const m=mini.getBoundingClientRect(),unit=Math.min(m.width/d.width,m.height/d.height);
     mini.dispatchEvent(new MouseEvent('click',{bubbles:true,cancelable:true,
       clientX:m.left+m.width/2+(item.col+.5-d.width/2)*unit,
       clientY:m.top+m.height/2+(item.row+.5-d.height/2)*unit}));
   }
   const tower=snap.objects.find(o=>o.id==='lighthouse'&&d.explored[o.row*d.width+o.col]);
   if(tower){
     const key=tower.stage_basis==='save'?'@tower_'+tower.tower:'@object_lighthouse';
     focus(tower);
     await wait(()=>drawn.has(key),'tower view '+key+' '+[...drawn.keys()].join(','));
     const instance=drawn.get(key),[l,t,w,h]=instance.draw;
     check(instance.model&&instance.down&&instance.size[1]>=240,'tower body');
     const cell=canvas.width/r.width*parseFloat(q('#zoom-label').textContent)*s/100;
     check(Math.abs(w/cell-3)<.45 && h/cell>4 && h/cell<6,'tower size '+[cell,w,h]);
     const pointer={bubbles:true,clientX:r.left+(instance.x+l+w/2)*r.width/canvas.width,
       clientY:r.top+(instance.y+t+h*.45)*r.height/canvas.height};
     canvas.dispatchEvent(new PointerEvent('pointermove',pointer));
     check(q('.mw-hover').textContent.includes('灯塔'),'hover tower '+q('.mw-hover').textContent);
     if(tower.stage_basis==='save'){
       check(q('.mw-hover').textContent.includes('存档'),'saved stage');
       if(tower.tower===0)check(q('.mw-hover').textContent.includes('废墟'),'unbuilt tower');
     }
     result.tower={key,size:instance.size,draw:instance.draw,hover:q('.mw-hover').textContent};
   }
   const gate=snap.objects.find(o=>o.id==='portal'&&d.explored[o.row*d.width+o.col]);
   if(gate){
     const key=gate.stage_basis==='save'?'@gate_'+gate.gate_parts:'@object_portal';
     focus(gate);
     await wait(()=>drawn.has(key),'gate view '+key);
     const instance=drawn.get(key);
     check(instance.model&&instance.down,'gate origin');
     if(gate.gate_parts===0)check(instance.size[1]<150,'empty gate has upper parts');
     result.gate={key,size:instance.size};
   }
   CanvasRenderingContext2D.prototype.drawImage=original;
   navigate('map','entities');await CTWLive.refresh();
   await wait(()=>q('#entity-grid [data-scene-art]'),'catalog previews');
   q('[data-entity-scope="all"]')?.click();
   const art=()=>q('[data-scene-art="@object_lighthouse"]');
   await wait(art,'lighthouse card');
   art().scrollIntoView({block:'center'});
   await wait(()=>art()?.querySelector('img')?.naturalHeight>0,'gallery image');
   art().click();
   const view=()=>q('.scene-art-dialog[open] .scene-art-view');
   const loaded=key=>view()?.dataset.rendered===key&&view()?.querySelector('img')?.naturalWidth>0;
   await wait(()=>loaded('@tower_7'),'default tower');
   const normal=view().querySelector('img').src;
   for(const [selector,value,key] of [['stage','0','@tower_0'],['season','16','@tower_16'],['stage','15','@tower_31']]){
     const pick=q('[data-art-'+selector+']');
     pick.value=value;
     pick.dispatchEvent(new Event('change',{bubbles:true}));
     await wait(()=>loaded(key),'variant '+key);
     check(view().querySelector('img').src!==normal,'same art '+key);
   }
   q('[data-close-art]').click();
   await wait(()=>!q('.scene-art-dialog'),'close gallery');
   check(!q('[data-live-entity-run]'),'preview did not open placement');
   for(const [type,key,target] of [['dragon_egg','@egg_1','@egg_3'],['portal','@gate_31','@gate_0']]){
     const card=()=>q('[data-scene-art="@object_'+type+'"]');
     await wait(card,'gallery '+type);
     card().scrollIntoView({block:'center'});
     await wait(()=>card()?.querySelector('img')?.naturalHeight>0,'thumbnail '+type);
     card().click();
     await wait(()=>loaded(key),'default '+type);
     const pick=q('[data-art-variant]'),before=view().querySelector('img').src;
     pick.value=target;pick.dispatchEvent(new Event('change',{bubbles:true}));
     await wait(()=>loaded(target),'variant '+target);
     check(before!==view().querySelector('img').src,'unchanged '+target);
     q('[data-close-art]').click();
     await wait(()=>!q('.scene-art-dialog'),'close '+type);
   }
   result.gallery=true;
   check(!window.__CTW_ERRORS?.length,'page errors');
   result.ok=true;
 }
 document.addEventListener('DOMContentLoaded',()=>run().catch(e=>result.error=String(e?.message||e).slice(0,280)).finally(()=>{
    document.title='CTW_TEST_RESULT:'+JSON.stringify(result);
 }),{once:true});
})();
