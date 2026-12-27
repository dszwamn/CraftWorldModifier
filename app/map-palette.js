// One registry per world. Numeric IDs are map block IDs, never inventory slots.
// Keep thumbnails in memory only. Count unique materials, not painted cells.
window.CTWMapPalette=function({invoke,currentMapSession,sameWorld,changed,draw}) {
  const valid=id=>Number.isInteger(id)&&id>=0&&id<65535;
  const colors={
    ore:'#98674e',earth:'#926544',plant:'#548252',build:'#a69279',
    nature:'#57909c',decor:'#ad8562',other:'#747e83'
  };
  const soils=['#9e704d','#946044','#82513d','#69433a','#523539'];
  const minerals={iron:'#cf8663',silver:'#c6d4df',diamond:'#73eced',crystal:'#84d0ee',gold:'#f0c85b',
    coal:'#38373e',mithril:'#5cc7bc',copper:'#e49667',tin:'#97abb7',roots:'#694336',
    sulfur:'#cbb743',salt:'#d3beb9',flint:'#4d5961',obsidian:'#4e435d',seed:'#b58c52'};
  const mineralKeys=Object.keys(minerals);
  function tone(key,group,id){
    const ore=mineralKeys.find(k=>key===k||key.endsWith('_'+k));
    if(ore)return minerals[ore];
    if(/(^|_)(sea|water|ocean)(_|$)/.test(key))return '#397aa9';
    if(/lava|magma/.test(key))return '#e36132';
    if(/snow|ice_block|^ice$/.test(key))return '#bcd7e2';
    if(/grass|leaf|leaves|bush|palm|fern|flower|lichen|moss|reed|algae|cactus|vine/.test(key))return '#609358';
    if(/wood|trunk|branch|timber|bark|tree|plank/.test(key))return '#845632';
    if(/granite|basalt/.test(key))return '#5f5c65';
    if(/sand|beach|desert/.test(key))return '#d6b579';
    if(/stone|rock|gravel|brick|cobble/.test(key))return '#838688';
    if(/clay|mud/.test(key))return '#aa6754';
    const soil=key.match(/^dirt([0-4]?)/);
    if(soil)return soils[Number(soil[1])];
    if(group&&group!=='other')return colors[group]||colors.other;
    // Distinct muted swatches for unlabelled additions (including local mods).
    return ['#807566','#687c72','#76727d','#8e7667','#789199','#a0804d','#7c8863'][id%7];
  }
  let data=null,stamp=0,revision=0,source='idle',entries=new Map(),rows=[],used=new Set();
  let fallbackNames=new Map(),asked=false;
  const cache=new Map(),misses=new Set(),waiting=new Map(),picks=new Map(),inFlight=new Set();
  const activeNames=new Set(),panelNames=new Set();
  const sceneKeys=new Set();
  const waterKeys=new Set(['lv1','lv2','lv3','lv4','lv5','surface','gradient','full'].map(s=>'@water_'+s));
  let pumping=false,frame=0;
  function reset(){
    ++stamp;++revision;
    data=null;source='idle';asked=false;rows=[];entries.clear();used.clear();fallbackNames.clear();
    cache.clear();misses.clear();waiting.clear();picks.clear();inFlight.clear();
    activeNames.clear();panelNames.clear();sceneKeys.clear();
    if(frame)cancelAnimationFrame(frame);
    frame=0;
  }
  const safeName=s=>typeof s==='string'&&s.length>0&&s.length<=128&&!/[\u0000-\u001f]/.test(s);
  function rebuild(){
    const seen=new Map(),inside=new Map();
    for(const id of data.front)if(valid(id))seen.set(id,1+(seen.get(id)||0));
    for(const id of data.w2)if(valid(id))inside.set(id,1+(inside.get(id)||0));
    const verified=new Set([...seen.keys(),...(data.front_palette||[]).filter(valid)]);
    const innerIds=new Set([...inside.keys(),...(data.inner_palette||[]).filter(valid)]);
    for(const id of [...verified,...innerIds])if(!entries.has(id))entries.set(id,{id});
    for(const e of entries.values()){
      const x=fallbackNames.get(e.id);
      e.count=seen.get(e.id)||0;e.inner=inside.get(e.id)||0;
      e.placeable=!!e.simple||verified.has(e.id);
      e.innerPlaceable=e.placeable||innerIds.has(e.id);
      e.key=e.name||x?.name||'';
      e.label=e.title||x?.title||e.key||('方块 #'+e.id);
      e.kind=e.group||x?.group||'other';
      const identity=e.label+' '+e.key+' '+e.id;
      if(e.identity!==identity){
        e.identity=identity;
        e.shortTitle=e.label.replace(/泥土（第(\d+)层） · (.+)/,'$1层·$2').replace(/泥土（第(\d+)层）/,'$1层泥土');
        e.color=tone(e.key.toLowerCase(),e.kind,e.id);
        e.query=(identity+' '+e.shortTitle).toLowerCase();
      }
    }
    const byCount=(a,b)=>(b.count-a.count)||(b.inner-a.inner)||(a.id-b.id);
    rows=[...entries.values()].sort(byCount);
    // Water shares the 176 map slots. Reserve only on worlds containing water.
    activeNames.clear();
    if(data.water?.some(v=>v&31))for(const key of waterKeys)activeNames.add(key);
    used=new Set(rows.filter(e=>e.key&&(e.count||e.inner)).slice(0,176-activeNames.size).map(e=>e.id));
    for(const id of used)activeNames.add(entries.get(id).key);
    revision++;
  }
  function update(next){
    if(!next)return;
    if(data&&!sameWorld(data,next))reset();
    if(next!==data){data=next;rebuild();}
    if(asked)return;
    const owner=currentMapSession(next);
    if(!owner)return;
    asked=true;source='loading';
    const token=stamp;
    invoke('map_block_catalog',owner).then(result=>{
      if(token!==stamp)return;
      if(!result?.ok||!sameWorld(next,result)||!Array.isArray(result.blocks)||!result.blocks.length||
        result.blocks.length>16384)throw Error('catalog');
      const fresh=new Map();
      for(const b of result.blocks){
        if(!valid(b?.id)||!safeName(b.name)||!safeName(b.title)||fresh.has(b.id)||
           typeof b.simple!=='boolean')throw Error('block');
        fresh.set(b.id,b);
      }
      entries=fresh;source='ready';
    }).catch(()=>{if(token===stamp)source='observed';}).finally(()=>{
      if(token!==stamp)return;
      rebuild();changed();
    });
  }
  function backupNames(items){
    if(!data)return;
    for(const item of items)if(valid(item.id)&&safeName(item.name)&&safeName(item.title))
      fallbackNames.set(item.id,item);
    rebuild();changed();
  }
  function refresh(){
    // A missing catalog or thumbnail may have become available after loading.
    if(source==='observed')asked=false;
    misses.clear();
  }
  function request(id,priority=false){
    const key=entries.get(id)?.key;
    if(!key||waterKeys.has(key)||(!priority&&!used.has(id)))return;
    return requestKey(key,priority);
  }
  function water(part){
    const key='@water_'+part;
    if(waterKeys.has(key)&&activeNames.has(key))return requestKey(key,false);
  }
  function scenic(key){
    if(!/^@(?:scene_(?:sky|cave[1-4])|egg_[123]|gate_(?:[0-9]|[12][0-9]|3[01])|tower_(?:[0-7]|1[5-9]|2[0-3]|31)|object_[-a-z0-9_ ]{1,96})$/.test(key))return;
    if(!sceneKeys.has(key)){
      // Room for all catalog types, both tower skins and the backgrounds.
      if(sceneKeys.size>=112)return cache.get(key);
      sceneKeys.add(key);
    }
    return requestKey(key,false);
  }
  function requestKey(key,priority){
    // Reserve space for 176 map textures and 80 visible palette entries.
    if(priority&&!activeNames.has(key)&&!panelNames.has(key)){
      if(panelNames.size>=80)return cache.get(key);
      panelNames.add(key);
    }
    const img=cache.get(key);
    if(img){
      if(priority){cache.delete(key);cache.set(key,img);}
      return img;
    }
    if(misses.has(key)||inFlight.has(key))return;
    if(priority){
      if(picks.size>100)picks.delete(picks.keys().next().value);
      picks.set(key,true);
    }else waiting.set(key,true);
    if(!pumping&&!frame)frame=requestAnimationFrame(pump);
  }
  async function pump(){
    frame=0;
    if(pumping||(!waiting.size&&!picks.size))return;
    const token=stamp;
    // A scene may use an entire rig and several game atlases. Keep those
    // jobs short so a long catalog never blocks terrain or the next input.
    const pending=[...new Set([...picks.keys(),...waiting.keys()])];
    const heavy=key=>key.startsWith('@object_')||key.startsWith('@tower_')||key.startsWith('@gate_')||key.startsWith('@egg_');
    const fast=pending.filter(k=>!heavy(k)).slice(0,32);
    const names=fast.length?fast:pending.slice(0,3);
    for(const name of names){picks.delete(name);waiting.delete(name);inFlight.add(name);}
    pumping=true;
    try{
      const reply=await invoke('map_block_tiles',{names});
      if(token!==stamp)return;
      const images=new Map();
      if(reply?.ok&&Array.isArray(reply.tiles))for(const t of reply.tiles){
        const scene=sceneKeys.has(t?.name);
        if(!t||!inFlight.has(t.name)||typeof t.src!=='string'||t.src.length>(scene?98304:10000)||
           !t.src.startsWith('data:image/png;base64,'))continue;
        const img=new Image(32,32);
        img.cutout=t.cutout===true;img.icon=t.icon===true;
        img.home=t.name==='@object_home' && t.home===true;
        if(scene){
          const pair=(a,lo,hi)=>Array.isArray(a)&&a.length===2&&a.every(n=>Number.isFinite(n)&&n>=lo&&n<=hi);
          img.sceneKey=t.name;
          img.down=t.down===true;
          img.model=t.model===true&&pair(t.size,.01,65536)&&pair(t.pivot,0,1);
          if(img.model){img.size=t.size;img.pivot=t.pivot;}
        }
        img.src=t.src;
        images.set(t.name,img);
      }
      await Promise.all([...images].map(async([name,img])=>{
        try{
          await img.decode();
          if(token!==stamp)return;
          if(sceneKeys.has(name)?!(img.naturalWidth>0&&img.naturalWidth<=128&&img.naturalHeight>0&&img.naturalHeight<=128):
            img.naturalWidth!==32||img.naturalHeight!==32)return;
          cache.set(name,img);
        }catch{/* use a swatch */}
      }));
      if(token!==stamp)return;
      for(const name of names)if(!cache.has(name))misses.add(name);
      if(cache.size>256+sceneKeys.size){
        for(const key of cache.keys()){
          if(cache.size<=256+sceneKeys.size)break;
          if(!activeNames.has(key)&&!panelNames.has(key)&&!sceneKeys.has(key))cache.delete(key);
        }
      }
    }catch{
      if(token===stamp)for(const name of names)misses.add(name);
    }finally{
      if(token===stamp)for(const name of names)inFlight.delete(name);
      pumping=false;
      if(token===stamp)draw();
      if(picks.size||waiting.size)frame=requestAnimationFrame(pump);
    }
  }
  const entry=id=>entries.get(id);
  const name=id=>entry(id)?.title||fallbackNames.get(id)?.title||'';
  const color=id=>entry(id)?.color||tone('','other',id);
  const label=id=>id===65535?'空':(name(id)?name(id)+' ':'')+'#'+id;
  function swatches(container){
    if(!container)return;
    if(container.matches('.map-workspace,[data-map-front],.mw-space'))panelNames.clear();
    for(const node of container.querySelectorAll('[data-mw-swatch]')){
      const id=Number(node.dataset.mwSwatch);
      if(!valid(id))continue;
      const img=request(id,true);
      if(node.swatchId!==id||node.swatchRev!==revision||node.swatchSrc!==img?.src){node.style.backgroundColor=img?.cutout?'var(--panel2)':color(id);node.swatchId=id;node.swatchRev=revision;}
      if(node.swatchSrc!==img?.src){
        node.style.backgroundImage=img?'url("'+img.src+'")':'none';
        node.swatchSrc=img?.src;
      }
    }
  }
  return {update,reset,refresh,entry,color,name,label,swatches,request,water,scenic,backupNames,
    unavailable:key=>misses.has(key),
    rows:()=>rows,revision:()=>revision,source:()=>source};
};
