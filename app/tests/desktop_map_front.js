// Opt-in desktop smoke test. The existing editor probes toggle editing and
// submit unchanged values or invalid requests. Layer checks only inspect UI.
(() => {
  if(window!==window.top)return;
  const result={ok:false};
  const check=(ok,reason)=>{if(!ok)throw Error(reason);};
  async function until(fn,reason){
    for(let n=0;n<100;n++){
      const value=fn();
      if(value)return value;
      await new Promise(resolve=>setTimeout(resolve,65));
    }
    throw Error(reason);
  }
  async function readTiles(api,names,water=false){
    const hit=new Set(),seen=new Set();
    const ctx=water?document.createElement('canvas').getContext('2d'):null;
    for(let i=0;i<names.length;i+=32){
      const batch=names.slice(i,i+32);
      const reply=await api('map_block_tiles',{names:batch});
      check(reply?.ok&&Array.isArray(reply.tiles),'map_block_tiles response');
      for(const tile of reply.tiles){
        check(batch.includes(tile.name)&&!seen.has(tile.name),'unexpected or duplicate tile');
        seen.add(tile.name);
        if(typeof tile.src!=='string'||tile.src.length>10000||!tile.src.startsWith('data:image/png;base64,'))continue;
        const image=new Image();
        image.src=tile.src;
        try{await image.decode();}catch{continue;}
        if(image.naturalWidth!==32||image.naturalHeight!==32)continue;
        if(water){
          ctx.clearRect(0,0,32,32);
          ctx.drawImage(image,0,0);
          const pixels=ctx.getImageData(0,0,32,32).data;
          if(!pixels.some((v,j)=>j%4===3&&v>0&&(tile.name==='@water_full'||v<255)))continue;
        }
        hit.add(tile.name);
      }
    }
    return hit;
  }
  async function inspectMaterials(api,scan,registry){
    const water=['@water_lv1','@water_lv2','@water_lv3','@water_lv4','@water_lv5',
      '@water_surface','@water_gradient','@water_full'];
    const wet=await readTiles(api,water,true);
    result.waterTiles={requested:water.length,hits:wet.size,missing:water.filter(n=>!wet.has(n))};
    const byId=new Map(registry.blocks.map(b=>[b.id,b.name]));
    const ids=values=>[...new Set(values)].filter(id=>id!==65535);
    const front=ids(scan.front),inner=ids(scan.w2);
    const names=list=>[...new Set(list.map(id=>byId.get(id)).filter(Boolean))];
    const hit=await readTiles(api,names([...front,...inner]));
    const coverage=(list,values)=>{
      const named=names(list),missing=named.filter(n=>!hit.has(n));
      const unknown=list.filter(id=>!byId.get(id));
      const fallback=new Set(list.filter(id=>!hit.has(byId.get(id))));
      return {present:list.length,namedOptions:named.length,hits:named.length-missing.length,
        missingCount:missing.length,missing:missing.slice(0,16),unknown:unknown.length,
        fallbackTypes:fallback.size,fallbackCells:values.reduce((n,id)=>n+Number(fallback.has(id)),0)};
    };
    // Keep the existing top-level foreground counters. Count distinct IDs
    // separately from cells and exclude empty space on both layers.
    result.registered=registry.blocks.length;
    Object.assign(result,coverage(front,scan.front));
    result.innerMaterials=coverage(inner,scan.w2);
    check(wet.size===water.length,'missing or invalid water tiles: '+result.waterTiles.missing.join(', '));
    const frontNames=new Set(names(front));
    check(['dirt','stone','dirt_iron'].every(n=>frontNames.has(n)&&hit.has(n)),'local assets');
  }
  function inspectLayers(q,canvas,scan,at){
    const data=canvas.lastMap,layer=q('#map-layer'),texture=q('#map-texture');
    check(data?.pid===scan.pid&&data.signature===scan.signature&&data.world_session===scan.world_session&&
      data.front[at]===scan.front[at],'displayed map changed');
    const chip=key=>q('[data-map-front-layer="'+key+'"]');
    const empty=65535,inner=data.w2[at],level=data.water[at]&31;
    result.selected={front:data.front[at],inner,water:level};
    result.layers=[];
    const read=(view,key)=>{
      const panel=q('[data-map-front]'),title=key==='inner'?'内层':'前景';
      const id=key==='inner'?inner:data.front[at];
      const pressed=chip(key).getAttribute('aria-pressed');
      const target=q('[data-map-front-target] small').textContent;
      const clearDisabled=q('[data-map-front-clear]').disabled,pickDisabled=q('[data-map-front-pick]').disabled;
      result.layers.push({view:layer.value,editor:panel.dataset.editLayer,target,pressed,clearDisabled,pickDisabled});
      check(layer.value===view&&panel.dataset.editLayer===key&&target===title+'目标','layer state '+view);
      check(pressed==='true'&&chip(key==='inner'?'front':'inner').getAttribute('aria-pressed')==='false',
        'layer selection '+view);
      check(chip(key).querySelector('span').textContent.trim().endsWith(id===empty?'空':'#'+id)&&
        clearDisabled===(id===empty)&&pickDisabled===(id===empty),'layer controls '+key);
      check(texture.disabled===(view==='water')&&q('#map-selection-details .mw-meta span').textContent
        .startsWith('水位 '+level+' · '),'water controls '+view);
    };
    const switchView=(view,key)=>{
      layer.value=view;
      layer.dispatchEvent(new Event('change',{bubbles:true}));
      read(view,key);
    };
    // Hover other real cells without selecting them or activating placement.
    const hover=(index,expected)=>{
      const r=canvas.getBoundingClientRect(),s=Math.min(r.width/data.width,r.height/data.height);
      const x=index%data.width,y=Math.floor(index/data.width);
      canvas.dispatchEvent(new PointerEvent('pointermove',{bubbles:true,
        clientX:r.left+r.width/2+(x+.5-data.width/2)*s,
        clientY:r.top+r.height/2+(y+.5-data.height/2)*s}));
      const label=q('.mw-hover'),text=label.textContent;
      check(!label.hidden&&text.startsWith(x+', '+y+' ')&&text.includes(expected),'hover '+expected);
      return text;
    };
    const innerOnly=data.w2.findIndex((id,i)=>id!==empty&&data.front[i]===empty&&data.explored[i]);
    const stacked=data.w2.findIndex((id,i)=>id!==empty&&data.front[i]!==empty&&data.explored[i]);
    const wet=data.water.findIndex((v,i)=>(v&31)&&data.explored[i]);
    read('both','front');
    switchView('w2','inner');
    const sample=innerOnly>=0?innerOnly:stacked>=0?stacked:at;
    result.innerHover=hover(sample,data.w2[sample]===empty?'空':'内层 ');
    if(data.w2[sample]!==empty)check(result.innerHover.endsWith('#'+data.w2[sample]),'inner ID');
    switchView('both','inner');
    const both=stacked>=0?stacked:at;
    result.bothHover=hover(both,'前景 ');
    // Material labels can themselves contain a middle dot.
    const layerIds=text=>[...text.matchAll(/#(\d+)(?=\s+·\s+(?:内层|水位)\s|$)/g)].map(m=>Number(m[1]));
    const ids=layerIds(result.bothHover);
    check(ids[0]===data.front[both],'foreground priority');
    if(stacked>=0)check(ids[1]===data.w2[both],'combined inner ID');
    const checkFallback=()=>{
      if(innerOnly>=0)check(layerIds(hover(innerOnly,'内层 '))[0]===data.w2[innerOnly],'inner fallback');
    };
    checkFallback();
    result.innerOnly=innerOnly>=0;
    result.stacked=stacked>=0;
    chip('front').click();read('front','front');
    checkFallback();
    chip('inner').click();read('w2','inner');
    switchView('front','front');
    switchView('water','front');
    const waterCell=wet<0?at:wet;
    result.waterHover=hover(waterCell,'水位 '+(data.water[waterCell]&31)+'/31');
    canvas.dispatchEvent(new PointerEvent('pointerout',{bubbles:true}));
    switchView('both','front');
  }
  async function run(){
    await until(()=>window.CTWLive&&window.navigate,'application');
    const api=window.__TAURI__.core.invoke, q=s=>document.querySelector(s);
    const scan=await api('map_scan');
    check(scan.ok&&scan.world_session&&scan.cells>0,'world');
    result.map=[scan.width,scan.height];
    result.version=window.__CTW_LIVE_VERSION;
    const at=scan.front.findIndex((value,index)=>[0,40,80,120,160,844,845,1263].includes(value) && scan.explored[index]===1 &&
        index%scan.width>scan.width*.25 && index%scan.width<scan.width*.75);
    check(at>=0,'ordinary tile');
    const row=Math.floor(at/scan.width),col=at%scan.width,front=scan.front[at];
    const guard={expected_pid:scan.pid,expected_signature:scan.signature,expected_world_session:scan.world_session};
    const registry=await api('map_block_catalog',guard);
    check(registry.ok&&Array.isArray(registry.blocks),'map block catalog');
    await inspectMaterials(api,scan,registry);
    window.navigate('map');
    await window.CTWLive.refresh();
    const toggle=await until(()=>q('[data-map-write-toggle]:enabled'),'no edit switch');
    check(scan.write_enabled===false&&toggle.getAttribute('aria-checked')==='false'&&!q('[data-map-front]'),'editor before switch');
    check(q('#map-layer').value==='both','default combined view');
    toggle.click();
    try{
      await until(()=>q('[data-map-front][data-materials="ready"]'),'runtime registry');
      const target=q('[data-map-front-target]'),query=q('.mw-query input');
      result.types=parseInt(q('.mw-count').textContent,10);
      check(result.types>new Set(scan.front).size&&q('[data-map-front-clear]').disabled,'expanded catalog without selection');
      result.visibleRows=document.querySelectorAll('[data-mw-block]').length;
      check(result.visibleRows>0&&result.visibleRows<120,'virtualized list');
      const canvas=q('#map-canvas'),r=canvas.getBoundingClientRect();
      const size=Math.min(r.width/scan.width,r.height/scan.height);
      const click=(type,x,y)=>canvas.dispatchEvent(new MouseEvent(type,{bubbles:true,cancelable:true,
        clientX:r.left+r.width/2+(x+.5-scan.width/2)*size,
        clientY:r.top+r.height/2+(y+.5-scan.height/2)*size}));
      check(q('[data-map-tool="hand"].active')&&!q('[data-map-tool="brush"].active'),'selection requires hand tool');
      click('click',col,row);
      check(q('#coordinate-text').textContent.includes(col+', '+row+' '),'grid coordinate');
      inspectLayers(q,canvas,scan,at);
      check(!q('[data-map-front-pick]').disabled&&!q('[data-map-front-clear]').disabled,'clear and sample');
      q('[data-map-front-pick]').click();
      check(target.textContent.includes('#'+front)&&q('[data-map-front-replace]').disabled,'picked foreground');
      const filter=value=>{query.value=value;query.dispatchEvent(new Event('input',{bubbles:true}));};
      filter('stone');
      const stone=await until(()=>q('[data-mw-block="845"]'),'stone = #845');
      result.stone=stone.innerText.trim();
      check(result.stone.includes('石头'),'stone title');
      stone.click();
      await until(()=>q('.mw-target i').style.backgroundImage.includes('data:image/png'),'stone preview');
      result.texture=true;
      filter('#1263');
      const granite=q('[data-mw-block="1263"]');
      check(granite&&granite.innerText.includes('花岗岩'),'granite');
      granite.click();check(target.textContent.includes('#1263'),'pick exact ID');
      filter('铁矿');
      check(q('[data-mw-block]'),'Chinese search');
      q('[data-mw-library]').click();
      check(q('.mw-open')&&q('.mw-library').getBoundingClientRect().width>r.width,'expand library');
      q('[data-mw-library]').click();
      filter('');
      const already=new Set(scan.front);
      const unused=registry.blocks.find(b=>b.simple&&!already.has(b.id)&&b.group==='ore');
      check(unused,'unseen material');
      filter('#'+unused.id);
      q('[data-mw-block]').click();
      check(!q('[data-map-front-replace]').disabled && target.textContent.includes('#'+unused.id),'new target');
      result.unseen=unused.id;
      q('[data-action="zoom-in"]').click();q('[data-action="zoom-in"]').click();
      q('[data-action="zoom-in"]').click();q('[data-action="zoom-in"]').click();q('[data-action="zoom-in"]').click();
      await until(()=>!q('.map-minimap').hidden&&parseInt(q('#zoom-label').textContent,10)>100,'zoom');
      // Force a tile into view and compare the terrain raster with textures off.
      const texture=q('#map-texture');
      const raster=()=>canvas.toDataURL('image/png');
      texture.click();const flat=raster();texture.click();
      await until(()=>raster()!==flat,'texture did not reach the map canvas');
      result.mapTextures=true;
      q('[data-action="fit-map"]').click();
      q('[data-mw-tab="locate"]').click();
      check(q('.mw-locate').offsetHeight>0&&q('.mw-library').offsetHeight===0,'locate');
      q('[data-mw-tab="area"]').click();
      check(q('[data-mr-mode="fill"]').offsetHeight>0&&q('.mw-locate').offsetHeight===0,'area');
      // Walk through a two-layer preview. Cancel before testing the native
      // command with an unchanged tile; never submit a replacement here.
      q('[data-mr-layer="inner"]').click();
      q('[data-mr-target="inner"]').click();
      const search=q('.mw-query input');
      search.value='#'+unused.id;search.dispatchEvent(new Event('input',{bubbles:true}));
      const pick=q('[data-mw-block="'+unused.id+'"]');
      check(pick&&pick.offsetHeight>0,'inner picker not available');
      pick.click();
      check(!q('[data-mr-apply]').disabled,'two layer preview');
      q('[data-mr-apply]').click();
      check(q('.mr-summary').querySelectorAll('li').length===2,'preview target count');
      q('.mr-confirmation [data-action="close-dialog"]').click();
      q('[data-mr-mode="environment"]').click();
      q('[data-mr-preset="31"]').click();
      check(q('[data-mr-water]').value==='31','water preset');
      q('.mr-old summary').click();
      check(q('[data-map-fill]').offsetHeight>0,'legacy radius');
      result.areaPreview=true;
      const bounds={left:col,top:row,right:col,bottom:row};
      const unchanged={mode:'fill',bounds,front:{target:front},expected:{front:[front]},changes:0};
      const noChange=await api('map_apply_selection',{...guard,plan:unchanged});
      check(noChange.ok&&noChange.verified&&noChange.changed===0&&noChange.batches===0,'no-op area '+(noChange.error||''));
      result.areaNoChange=true;
      const bad=await api('map_apply_selection',{...guard,plan:{...unchanged,expected:{front:[]}}});
      check(!bad.ok,'truncated input');
      const noUndo=await api('map_undo_selection',{...guard,undo_id:0});
      check(!noUndo.ok,'outdated undo ID');
      const terrain=await api('map_scan');
      const water=terrain.water[at]&31,explored=terrain.explored[at];
      const env=await api('map_apply_selection',{...guard,plan:{mode:'environment',bounds,water,
        explored:!!explored,expected:{water:[water],explored:[explored]},changes:0}});
      check(env.ok&&env.verified&&env.changed===0&&env.batches===0,'no-op environment '+(env.error||''));
      result.envNoChange=true;
      q('[data-mw-tab="tile"]').click();
      check(target.textContent.includes('#'+unused.id),'selection kept');
      const args={...guard,row,col,expected_front:front,front_id:front,restore:false};
      const stale=await api('map_replace_front',{...args,expected_world_session:scan.world_session.split('').map(x=>x==='a'?'b':'a').join('')});
      check(!stale.ok,'stale world rejected');
      const reply=await api('map_replace_front',args);
      check(reply.ok&&reply.verified&&reply.changed===0&&reply.front===front&&reply.before===front,
        'unchanged request '+(reply.error||''));
      check(reply.signature===scan.signature&&reply.world_session===scan.world_session,'same map');
      const sameInner=scan.w2[at];
      const innerResult=await api('map_replace_inner',{...guard,row,col,expected_inner:sameInner,inner_id:sameInner,restore:false});
      check(innerResult.ok&&innerResult.verified&&innerResult.changed===0&&innerResult.inner===sameInner&&
        innerResult.before===sameInner&&innerResult.world_session===scan.world_session,'same inner: '+(innerResult.error||''));
      result.innerNoChange=true;
      const again=await api('map_scan');
      check(again.ok&&again.world_session===scan.world_session&&again.signature===scan.signature&&
        again.front[at]===front&&again.w2[at]===result.selected.inner&&
        !again.front_edits.length&&!again.inner_edits.length&&!again.area_undo,'nothing changed');
      result.unchanged=true;
      result.staleRejected=!stale.ok;
      result.materials=q('[data-map-front]').dataset.materials;
      result.scroll=[q('.map-inspector').clientWidth,q('.map-inspector').scrollWidth];
      result.canRestore=q('[data-map-front-restore]').disabled===false;
    }finally{
      if(toggle.getAttribute('aria-checked')==='true')toggle.click();
      await until(()=>!q('[data-map-front]'),'editor did not close');
    }
    const off=await api('map_scan');
    check(off.write_enabled===false,'world editing still on');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
