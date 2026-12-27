// Production IPC, isolated local baseline files and a loaded read-only world.
(() => {
  'use strict';
  if (window!==window.top) return;
  const q=s=>document.querySelector(s),b=k=>q('[data-room-'+k+']');
  const result={ok:false,checks:0};
  const note=()=>b('message')?.textContent||'';
  const check=(v,msg)=>{if(!v) throw Error(msg); result.checks++;};
  const wait=async (test,msg)=>{
    const start=performance.now();
    while(!test()){
      if(performance.now()-start>18000) throw Error(msg+' '+note());
      await new Promise(resolve=>setTimeout(resolve,80));
    }
  };
  const run=async()=>{
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const status=await invoke('connection_status');
    check([27313933,27408575,27501645].includes(status.read_only_build),'read-only world required');
    window.navigate('map','structures');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-v2="scan-structures"]:enabled'),'scan button');
    q('[data-v2="scan-structures"]').click();
    await wait(()=>b('index'),'structure scan');
    check(!q('.scan-grid') && !b('export') && b('last').hidden,'explicit review only');
    const choices=Array.from(document.querySelectorAll('[data-room-index]'));
    result.diagrams=0;
    for(const choice of choices){
      if(/逐层匹配|分段匹配/.test(choice.innerText))continue;
      choice.click();
      await wait(()=>q('.scan-detail').dataset.current===choice.dataset.roomIndex,'candidate');
      const dropdown=q('.scan-review select');
      if(!dropdown)continue;
      for(const option of dropdown.options){
        dropdown.value=option.value;
        dropdown.dispatchEvent(new Event('change'));
        const diagram=q('.candidate-grid');
        check(!!diagram&&diagram.clientWidth>0&&diagram.clientHeight>0,'candidate details');
        check(!b('export')&&!b('generation')&&q('.candidate-key').textContent.includes('同格另有'),'no promotion');
        diagram.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
        check(q('.scan-cell').textContent.includes('前景')&&q('.scan-cell').textContent.includes('内层'),'candidate inspection');
        result.diagrams++;
      }
    }
    const rough=choices.find(el=>!/逐层匹配|分段匹配/.test(el.innerText));
    if(rough){
      if(!rough.parentElement.open)rough.click();
      await wait(()=>q('.scan-detail').dataset.current===rough.dataset.roomIndex,'rough');
      check(!b('export'),'approximate match exported');
    }
    const choice=choices.find(el=>/逐层匹配|分段匹配/.test(el.innerText));
    check(!!choice,'sample with complete layers required');
    choice.click();
    await wait(()=>b('export'),'capture button');
    check(!q('.room-history') && b('last').hidden && !note(),'no automatic export');
    const bad=await invoke('export_room_baseline',{review_key:'0'.repeat(64)});
    check(!bad.ok && bad.error.includes('变化'),'stale request');
    b('export').click();
    await wait(()=>!b('export')?.disabled,'capture');
    check(note().includes('.json') && !b('last').hidden,'capture '+note());
    check(q('.dialog').scrollWidth<=q('.dialog').clientWidth+1,'horizontal overflow');
    b('last').click();
    await wait(()=>q('.room-history') || !b('last')?.disabled,'review');
    const details=q('.room-history');
    check(!!details,'review '+note());
    const lines=details.innerText;
    check(lines.includes('已清空 0') && lines.includes('已替换 0'),'expected unchanged layers');
    check(lines.includes('缺失 0') && lines.includes('重复 0'),'expected same objects');
    check(lines.includes('原范围') && lines.includes('无法确认'),'template evidence');
    check(!q('.room-history [data-v2="delete-structure"]'),'no delete action');
    const canvas=q('.room-history canvas');
    canvas.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
    check(b('coordinate').textContent.includes('前景 ') && b('coordinate').textContent.includes('内层 '),'cell');
    check(q('.dialog').scrollHeight<=q('.dialog').clientHeight+1,'dialog overflow');
    result.layers=Number(lines.match(/仍相同\s*(\d+)/)?.[1]);
    result.objects=Number(lines.match(/原位置锚点\s*·\s*(\d+)/)?.[1]);
    check(result.layers>0 && result.objects>0,'room counts '+lines.slice(0,90));
    b('return').click();
    await wait(()=>b('export'),'return');
    check(!b('last').hidden && b('export').isConnected,'selection retained');
    const transfer=new DataTransfer();
    transfer.items.add(new File(['{"format":"broken"}'],'sample.json',{type:'application/json'}));
    b('file').files=transfer.files;
    b('file').dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>!b('import').disabled,'file rejected');
    check(note().includes('结构基准文件') && !b('last').hidden,'invalid file '+note());
    b('last').click();
    await wait(()=>q('.room-history'),'valid baseline retained');
    check(q('.room-history').innerText.includes('仍相同 '+result.layers),'previous after failure');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    result.ok=true;
  };
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
