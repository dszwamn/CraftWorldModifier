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
    await wait(()=>el('room'));
    check(el('both').hidden&&el('save').disabled,'no auto preview');
    const choose=(raw=pair)=>{
      const transfer=new DataTransfer();
      transfer.items.add(new File([raw],'room-pair.json',{type:'application/json'}));
      el('room-file').files=transfer.files;
      el('room-file').dispatchEvent(new Event('change',{bubbles:true}));
    };
    const status=s=>el('status').textContent.includes(s);
    const steps=()=>el('history').querySelectorAll('div').length;
    const ready=()=>!el('save').disabled&&status('结构归属未确认');
    stage='cancel and malformed input';
    choose();
    check(el('room').hidden && !el('both').hidden && el('add').disabled,'ask first');
    check(['front','inner','both','cancel'].every(k=>el(k).getBoundingClientRect().width>45),'layer picker');
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}));
    check(el('both').hidden&&!el('room').hidden&&steps()===0,'escape');
    choose('{');
    el('both').click();
    await wait(()=>status('有效的 JSON'));
    check(steps()===0&&el('save').disabled,'malformed document');
    choose(JSON.stringify({...JSON.parse(pair),revision:'f'.repeat(64)}));
    el('front').click();
    await wait(()=>status('摘要不匹配'));
    check(steps()===0&&el('save').disabled,'revision mismatch');
    for(const side of ['front','inner','both']) {
      stage='import '+side;
      choose();
      el(side).click();
      await wait(ready);
      const n=side==='both'?2:1;
      const totals=el('totals').textContent;
      check(steps()===1 && el('steps').textContent==='操作记录 · 1','one group');
      check(el('history').textContent.includes('test-room.map'),'label');
      check(el('layer').value===(side==='inner'?'inner':'front'),'layer');
      check(totals.includes('净变化 '+n+' 格')&&totals.includes('前景 '+Number(side!=='inner')+' · 内层 '+Number(side!=='front')),'counts');
      check(el('pan').getAttribute('aria-pressed')==='true' && el('add').disabled,'preview is not a selection');
      check(['left','top','right','bottom'].every(k=>el(k).value===''),'no bounding rectangle');
      check(status('保留 1 个关联锚点')&&status('不处理独立对象'),'objects');
      if(side==='both')break;
      el('undo').click();
      await wait(()=>!el('redo').disabled);
      check(steps()===0&&el('save').disabled,'undo layer');
    }
    stage='preview comparison';
    check(find('map-copy').scrollHeight<=find('map-copy').clientHeight+1,'editor fits');
    el('original').click();
    check(el('original').getAttribute('aria-pressed')==='true','original');
    el('copy').click();
    check(el('copy').getAttribute('aria-pressed')==='true','copy');
    stage='manual edit and undo';
    const {left,top}=JSON.parse(pair).after.baseline.outline.area;
    for(const [k,v] of Object.entries({left:left+1,right:left+1,top,bottom:top}))change(el(k),v,'input');
    change(el('target'),65535);
    el('add').click();
    await wait(()=>steps()===2&&ready());
    check(el('totals').textContent.includes('净变化 3 格')&&el('history').textContent.includes('2. 前景'),'new stroke');
    el('undo').click();
    await wait(()=>steps()===1&&ready());
    check(el('totals').textContent.includes('净变化 2 格'),'undo stroke only');
    el('undo').click();
    await wait(()=>steps()===0&&!el('redo').disabled);
    check(el('save').disabled && !status('关联锚点'),'undo pair');
    el('redo').click();
    await wait(()=>steps()===1&&ready());
    check(!el('redo').disabled&&el('totals').textContent.includes('净变化 2 格'),'redo pair');
    stage='invalid replacement';
    choose(pair.replace('test-room.map','altered.map'));
    el('both').click();
    await wait(()=>status('摘要不匹配'));
    check(steps()===1&&!el('save').disabled,'retain old review');
    stage='export';
    el('save').click();
    check(!el('confirm').hidden&&status('结构归属未确认')&&status('1 步，含 2 个清空区段'),'export preview');
    el('cancel').click();
    check(ready()&&el('confirm').hidden,'cancel export');
    el('save').click();
    el('confirm').click();
    await wait(()=>status('副本和草稿已导出'));
    check(el('status').textContent.endsWith(file),'output');
    stage='reopen a grouped draft';
    const catalogFile=catalog.slots[idx].files.find(f=>f.name===file);
    const observed=await invoke('preview_generation_copy',{source:{profile,slot,file,sha256:hash,
      size:catalogFile.size,modified_ms:catalogFile.modified_ms},document:pair,scope:'both'});
    check(observed.ok&&observed.project.clear_segments===2,'group size in draft');
    const draft=project=>{
      const dt=new DataTransfer();
      dt.items.add(new File([JSON.stringify(project)],'map-project.json',{type:'application/json'}));
      el('file').files=dt.files;
      el('file').dispatchEvent(new Event('change',{bubbles:true}));
    };
    draft({...observed.project,clear_segments:3});
    await wait(()=>status('清空区段数量无效'));
    check(steps()===1&&el('history').textContent.includes('test-room.map'),'bad group keeps evidence');
    draft(observed.project);
    await wait(()=>status('草稿已载入'));
    check(status('不含结构归属证据')&&steps()===1&&el('history').textContent.includes('清空组'),'anonymous grouped project');
    check(!el('left').value&&el('add').disabled,'no implied rectangle');
    el('undo').click();
    await wait(()=>steps()===0&&!el('redo').disabled);
    check(el('save').disabled,'one undo');
    el('redo').click();
    await wait(()=>steps()===1&&!el('save').disabled);
    check(el('redo').disabled&&el('totals').textContent.includes('净变化 2 格'),'one redo');
    document.querySelector('.dialog-head [data-action="close-dialog"]').click();
    check(!find('map-copy')&&find('saved-canvas').toDataURL()===original,'unmodified viewer');
    stage='post-generation check';
    const latest=window.__roomTest.latest;
    window.navigate('map','structures');
    await wait(()=>document.querySelector('[data-room-archive]'));
    const upload=(node,raw)=>{
      const transfer=new DataTransfer();
      transfer.items.add(new File([raw],'test.json',{type:'application/json'}));
      node.files=transfer.files;
      node.dispatchEvent(new Event('change',{bubbles:true}));
    };
    // Intercept only the native file chooser in the isolated test WebView.
    const nativeClick=HTMLInputElement.prototype.click;
    let chooser;
    HTMLInputElement.prototype.click=function(){if(this.type==='file'){chooser=this;return;}nativeClick.call(this);};
    try{document.querySelector('[data-room-archive]').click();}
    finally{HTMLInputElement.prototype.click=nativeClick;}
    check(!!chooser,'archive chooser');
    upload(chooser,pair);
    await wait(()=>document.querySelector('[data-rf-file]'));
    check(!find('room-follow')&&document.querySelector('[data-rf-choose]'),'explicit follow-up');
    const recent=document.querySelector('[data-rf-file]');
    upload(recent,JSON.stringify(JSON.parse(pair).before));
    await wait(()=>document.querySelector('[data-room-pair-note]')?.textContent.includes('晚于'));
    check(!find('room-follow')&&!document.querySelector('[data-rf-choose]').disabled,'old baseline rejected');
    upload(recent,latest);
    await wait(()=>find('room-follow'));
    const msg=find('room-follow').innerText;
    check(msg.includes('2 清空')&&msg.includes('1 仍在'),'layers cleared, anchor kept');
    check(msg.includes('同名同格仍在')&&msg.includes('gate')&&!msg.includes('tree'),'unchanged tree kept separate');
    check(document.querySelectorAll('[data-rf-kind]').length===1,'remaining issue only');
    change(find('rf-state'),'all');
    check(document.querySelectorAll('[data-rf-kind]').length===3,'all layer and object rows');
    change(find('rf-type'),'layer');
    check(document.querySelectorAll('[data-rf-kind]').length===2,'layer filter');
    const dialog=find('room-follow').closest('.dialog');
    check(dialog.scrollHeight<=dialog.clientHeight+1&&dialog.scrollWidth<=dialog.clientWidth+1,'follow-up layout');
    document.querySelector('[data-rf-back]').click();
    check(!find('room-follow')&&!!document.querySelector('[data-rf-choose]'),'archive restored');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    Object.assign(result,{ok:true,source:hash,synthetic:true,layers:2});
  }
  document.addEventListener('DOMContentLoaded',()=>{
    run().catch(e=>{result.stage=stage;result.error=String(e.message||e).slice(0,190);})
      .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);});
  },{once:true});
})();
