// Opt-in Windows integration test using real read-only disk maps and IPC.
// The Rust harness routes all exports and settings to a temporary directory.
(() => {
  'use strict';
  if (window!==window.top) return;
  let stage='startup';
  const result={ok:false,checks:0};
  const find=id=>document.querySelector('#'+id);
  const el=k=>find('mc-'+k);
  const check=(ok,error)=>{if(!ok) throw Error(error);result.checks++;};
  const wait=async ready=>{
    const started=performance.now();
    while(!ready()) {
      if (performance.now()-started>18000)
        throw Error('timeout '+(el('status')?.textContent||find('saved-hint')?.textContent||''));
      await new Promise(done=>setTimeout(done,65));
    }
  };
  const change=(node,value,event='change')=>{
    node.value=String(value);
    node.dispatchEvent(new Event(event,{bubbles:true}));
  };
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke && window.CTWLive);
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('saves','maps');
    await window.CTWLive.refresh();
    const catalog=await invoke('get_save_manager_catalog');
    await wait(()=>find('saved-slot')?.options.length===catalog.slots.length);
    check(find('saved-edit').disabled,'editor must require a read');
    stage='select world';
    const {profile,slot,file,hash,pair}=window.__roomTest;
    const idx=catalog.slots.findIndex(s=>s.profile===profile&&s.slot===slot);
    check(idx>=0,'source slot');
    change(find('saved-slot'),idx);
    change(find('saved-file'),file);
    find('saved-load').click();
    await wait(()=>!find('saved-edit').disabled);
    check(find('saved-stamp').textContent.includes(hash.slice(0,12)),'saved map hash');
    const original=find('saved-canvas').toDataURL();
    find('saved-edit').click();
    await wait(()=>el('template'));
    const status=word=>el('status').textContent.includes(word);
    const count=()=>el('history').querySelectorAll('div').length;
    const open=async()=>{
      el('template').click();
      await wait(()=>!el('placement').hidden&&!el('search').disabled);
    };
    const select=(name)=>{change(el('search'),name,'input');change(el('files'),name);};
    const {name,width,height}=window.__roomTest;
    const pos=(x,y)=>{change(el('x'),x,'input');change(el('y'),y,'input');};
    stage='embedded hints';
    check(el('placement').hidden&&el('pan').getAttribute('aria-pressed')==='true','default view');
    await open();
    const matched=el('files').options.length;
    check(matched>0&&el('match').checked&&!el('files').value&&el('accept').disabled&&el('layout').hidden,'no preview on open');
    check(el('save').hidden&&el('editor').hidden&&!el('cancel').hidden,'temporary panel');
    check(el('placement').scrollHeight<=el('placement').clientHeight+1,'layout');
    el('match').click();
    check(el('files').options.length===1367,'full list');
    select('portal.map');
    check(!el('variants').hidden&&el('variant').options.length===25&&el('stage').disabled,'explicit segment choice');
    change(el('variant'),24);
    check(!el('stage').disabled&&el('accept').disabled,'selection only');
    for(const [file,n] of [['portal_old.map',16],['portal_m.map',3],['ww_portal_01.map',4]]){
      select(file);
      check(el('stage').disabled&&el('shape').textContent.includes('分段'),'disallow whole sheet');
      check(el('variant').options.length===n+1&&!el('variants').hidden&&el('summary').innerText.includes('每组手选'),'numbered sections '+file);
      change(el('variant'),n);
      check(!el('stage').disabled&&el('accept').disabled&&count()===0,'manual layout only');
    }
    el('match').click();
    select(name);
    check(el('variants').hidden&&el('shape').textContent.includes('材质匹配'),'matching fixed template');
    stage='bounds and cancellation';
    pos(width-1,height-1);
    el('stage').click();
    await wait(()=>status('超出地图'));
    check(el('accept').disabled&&count()===0,'reject overflow');
    pos(1,1);
    el('near').click();
    await wait(()=>!el('accept').disabled);
    check(status('仅预览')&&count()===0&&el('save').hidden,'no implicit changes');
    check(status('固定对象占')&&status('不生成独立对象'),'fixed object summary');
    check(!el('locations').value,'object overlay off by default');
    if(!el('locations').hidden){
      change(el('locations'),'all');
      check(el('point').textContent.includes('位置仅供核对'),'show all projected positions');
      change(el('locations'),'0');
      check(el('point').textContent.includes('模板 · '),'locate one');
      el('original').click();
      check(el('locations').disabled&&!el('point').textContent.includes('模板 · '),'hide on original');
      el('copy').click();
      check(!el('locations').disabled&&el('point').textContent.includes('模板 · '),'resume on preview');
    }
    const x=+el('x').value,y=+el('y').value;
    el('see-inner').click();
    await wait(()=>el('display').textContent.includes('内层'));
    check(el('see-inner').getAttribute('aria-pressed')==='true','layer display');
    pos(x,y);
    check(el('accept').disabled&&el('locations').hidden&&!el('all').hidden,'invalidate on edit');
    el('stage').click();
    await wait(()=>!el('accept').disabled);
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}));
    check(el('placement').hidden&&count()===0&&el('save').disabled,'escape preserves draft');
    stage='commit and repeated request';
    await open();
    select(name);pos(x,y);
    el('stage').click();await wait(()=>!el('accept').disabled);
    const summary=el('summary').textContent;
    el('accept').click();
    check(!el('save').disabled&&count()===1&&el('history').textContent.includes('放置'),'one group');
    check(el('add').disabled&&!el('left').value&&status('不生成独立对象'),'no rectangle or object');
    const firstTotals=el('totals').textContent;
    await open();
    select(name);pos(x,y);el('stage').click();
    await wait(()=>status('全部相同'));
    check(count()===1&&el('accept').disabled,'same layers');
    pos(Math.floor(width/2),1);
    el('near').click();
    await wait(()=>!el('accept').disabled);
    check(el('summary').textContent.includes('新增前景'),'new preview');
    el('cancel').click();
    check(el('totals').textContent===firstTotals&&count()===1&&!el('save').disabled,'cancel keeps earlier group');
    await open();select(name);pos(Math.floor(width/2),1);el('near').click();
    await wait(()=>!el('accept').disabled);
    el('accept').click();
    const finalTotals=el('totals').textContent;
    check(count()===2&&finalTotals!==firstTotals,'two groups');
    stage='undo and redo';
    for(let n=1;n>=0;n--){
      el('undo').click();
      await wait(()=>count()===n&&!el('redo').disabled);
      check(n?el('totals').textContent===firstTotals:el('save').disabled,'undo group');
    }
    for(let n=1;n<=2;n++){
      el('redo').click();
      await wait(()=>count()===n&&!el('save').disabled);
      check(el('totals').textContent===(n===1?firstTotals:finalTotals),'redo group');
    }
    stage='independent export';
    el('save').click();
    check(status('2 步')&&status('2 组放置'),'confirmation');
    el('confirm').click();
    await wait(()=>status('副本和草稿已导出'));
    check(el('status').textContent.endsWith(file),'export path');
    stage='draft replay';
    const meta=catalog.slots[idx].files.find(f=>f.name===file);
    const source={profile,slot,file,sha256:hash,size:meta.size,modified_ms:meta.modified_ms};
    const request={scope:'both',variant:null,left:x,top:y,nearest:false};
    const first=await invoke('preview_template_copy',{source,filename:name,request,steps:[]});
    const fresh=await invoke('preview_template_copy',{source,filename:name,steps:first.project.steps,
      placement_sources:first.project.placement_sources,
      fill_groups:first.project.fill_groups,request:{...request,left:Math.floor(width/2),top:1,nearest:true}});
    check(fresh.ok&&fresh.project.fill_groups.length===2,'rebuild');
    const refs=fresh.project.placement_sources;
    check(refs.length===2&&refs.every((r,i)=>r.start===fresh.project.fill_groups[i].start&&r.file===name&&
      r.left===fresh.verified_placements[i].area.left&&r.top===fresh.verified_placements[i].area.top&&r.variant===null&&
      r.scope==='both'&&r.template_sha256===first.placement.template_sha256),'exact origin, not search origin');
    check(first.placement.fixed_cells===fresh.placement.fixed_cells&&first.placement.object_conflicts===0&&
      fresh.placement.object_conflicts<fresh.placement.examined,'same fixed object cells after first placement');
    result.fixed_cells=fresh.placement.fixed_cells;
    result.positions=first.placement.object_locations?.length??null;
    check(el('locations').hidden&&!el('all').hidden,'no object references after commit');
    const draft=doc=>{
      const dt=new DataTransfer();
      dt.items.add(new File([JSON.stringify(doc)],'map-project.json',{type:'application/json'}));
      el('file').files=dt.files;
      el('file').dispatchEvent(new Event('change',{bubbles:true}));
    };
    draft({...fresh.project,fill_groups:[{start:0,count:1},{start:0,count:1}]});
    await wait(()=>status('重叠'));
    check(count()===2&&el('totals').textContent===finalTotals,'bad group rejected');
    draft({...fresh.project,placement_sources:[refs[1],refs[0]]});
    await wait(()=>status('分组顺序'));
    check(count()===2&&el('totals').textContent===finalTotals,'reject source order');
    draft({...fresh.project,placement_sources:[{...refs[0],template_sha256:'0'.repeat(64)},refs[1]]});
    await wait(()=>status('模板摘要已变'));
    check(count()===2&&el('totals').textContent===finalTotals,'reject source hash');
    const legacy={...fresh.project};delete legacy.placement_sources;
    draft(legacy);
    await wait(()=>status('草稿已载入'));
    check(el('history').textContent.includes('放置组')&&count()===2&&!el('history').querySelector('[data-fill]'),'legacy groups remain anonymous');
    draft({...fresh.project,placement_sources:[refs[1]]});
    await wait(()=>status('草稿已载入')&&el('history').querySelectorAll('[data-fill]').length===1);
    check(el('history').textContent.includes('放置组')&&count()===2,'mixed groups');
    draft(fresh.project);
    await wait(()=>status('草稿已载入')&&el('history').querySelectorAll('[data-fill]').length===2);
    const names=Array.from(el('history').querySelectorAll('[data-fill]'));
    check(names.every((e,i)=>e.textContent.includes(first.placement.name)&&e.title.includes('('+refs[i].left+', '+refs[i].top+')')),'reloaded template names');
    names[0].click();
    check(status(name)&&status('当前仍匹配')&&!el('left').value&&el('add').disabled,'locate without rectangle');
    el('undo').click();
    await wait(()=>count()===1&&!el('redo').disabled);
    check(el('totals').textContent===firstTotals,'restored group boundary');
    el('redo').click();
    await wait(()=>count()===2&&!el('save').disabled);
    check(el('totals').textContent===finalTotals,'restored result');
    el('undo').click();
    await wait(()=>count()===1&&!el('redo').disabled);
    const s=first.project.steps[0];
    change(el('layer'),s.layer);
    for(const key of ['left','top','right','bottom'])change(el(key),s[key],'input');
    change(el('target'),65535);
    el('add').click();
    await wait(()=>count()===2&&!el('undo').disabled);
    check(el('redo').disabled&&el('history').querySelectorAll('[data-fill]').length===1&&
      el('history').querySelector('b').textContent.includes('/'),'branch displays overwritten layers');
    el('undo').click();
    await wait(()=>count()===1&&!el('redo').disabled);
    check(!el('history').querySelector('b').textContent.includes('/')&&el('totals').textContent===firstTotals,'undo restores layer counts');
    window.confirm=()=>true;
    document.querySelector('.dialog-head [data-action="close-dialog"]').click();
    check(!find('map-copy')&&find('saved-canvas').toDataURL()===original,'unchanged source');
    stage='project hand-picked parts';
    const manual=window.__roomTest.manual;
    const index=catalog.slots.findIndex(s=>s.profile===manual.profile&&s.slot===manual.slot);
    check(index>=0,'compatible segmented world');
    change(find('saved-slot'),index);
    change(find('saved-file'),manual.file);
    find('saved-load').click();
    await wait(()=>!find('saved-edit').disabled&&find('saved-stamp').title===manual.hash);
    find('saved-edit').click();
    await wait(()=>el('template'));
    await open();
    change(el('scope'),'inner');
    select('portal_old.map');
    change(el('variant'),8);
    check(el('shape').textContent.includes('材质匹配')&&el('locations').hidden,'manual choice has no automatic preview');
    pos(0,0);el('near').click();
    await wait(()=>!el('accept').disabled||el('status').dataset.state==='error');
    check(!el('accept').disabled&&!el('locations').value&&!el('locations').hidden&&el('locations').options.length===3,'portal marker');
    check(+el('x').value===manual.area.left&&+el('y').value===manual.area.top,'manual origin');
    check(!status('未标出')&&!status('未核实'),'complete projection');
    change(el('locations'),'0');
    check(el('point').textContent.includes('模板 · ')&&!count()&&el('locations').selectedOptions[0].textContent.includes(
      '('+(manual.area.left+10)+', '+(manual.area.top+6)+')'),'manual preview position');
    result.manual=['portal_old.map',8,1];
    stage='independent template layout';
    const ss=k=>find('ss-'+k),ready=()=>wait(()=>ss('back')&&!ss('back').disabled);
    const escape=()=>window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}));
    const priorSummary=el('summary').innerText;
    check(!el('layout').hidden&&!el('layout').disabled,'verified template entry '+el('status').textContent);
    el('layout').click();await ready();
    check(find('map-copy').inert&&ss('heading').innerText.includes('模板布局')&&ss('export').hidden,'template session '+ss('message').textContent);
    ss('inspect').click();await ready();
    const text=document.querySelector('.ss-compare p')?.textContent;
    check(text?.includes('portal_old.map #8')&&text.includes('内层')&&text.includes('('+manual.area.left+', '+manual.area.top+')'),'template origin '+ss('message').textContent);
    result.layout=['[data-layout-record]','[data-layout-skipped]'].map(k=>document.querySelectorAll(k).length);
    check(result.layout[0]===1&&!result.layout[1],'one template position');
    escape();
    check(!find('sc-back')&&!ss('panel').hidden&&find('map-copy').inert,'escape one level');
    ss('next').click();await ready();
    check(ss('next').disabled&&!ss('undo').disabled&&ss('working').innerText.endsWith('objects.json'),'apply '+ss('message').textContent);
    ss('undo').click();await ready();
    check(ss('next').textContent==='重做一步'&&ss('undo').disabled,'undo');
    escape();
    check(!ss('panel')&&!find('map-copy').inert&&document.activeElement===el('layout')&&
      !el('accept').disabled&&el('summary').innerText===priorSummary&&el('locations').value==='0'&&!count(),'return to same preview');
    change(el('scope'),'both');
    check(el('locations').hidden&&el('accept').disabled&&el('layout').hidden,'scope invalidates projected objects');
    change(el('scope'),'inner');
    select('portal_old.map');change(el('variant'),8);pos(0,0);
    el('near').click();
    await wait(()=>!el('accept').disabled);
    el('accept').click();
    check(el('layout').hidden,'draft has no pending layout');
    const meta2=catalog.slots[index].files.find(f=>f.name===manual.file);
    const segmented=await invoke('preview_template_copy',{
      source:{profile:manual.profile,slot:manual.slot,file:manual.file,sha256:manual.hash,size:meta2.size,modified_ms:meta2.modified_ms},
      filename:'portal_old.map',request:{left:0,top:0,scope:'inner',nearest:true,variant:8},steps:[]});
    check(segmented.ok&&segmented.project.placement_sources[0].variant===8,'manual variant saved');
    draft(segmented.project);
    await wait(()=>status('草稿已载入'));
    const mark=el('history').querySelector('[data-fill]');
    check(mark.textContent.includes('#8')&&mark.title.includes('内层')&&mark.title.includes('portal_old.map'),'restored segmented origin');
    document.querySelector('.dialog-head [data-action="close-dialog"]').click();
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    Object.assign(result,{ok:true,source:hash,matched,name,summary,hash:fresh.project.candidate_sha256,cells:fresh.project.cells});
  }
  document.addEventListener('DOMContentLoaded',()=>{
    run().catch(e=>{result.stage=stage;result.error=String(e.message||e).slice(0,190);})
      .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);});
  },{once:true});
})();
