// Loaded-world test. Never submits the destructive dialog or a training plan.
(() => {
  if (window !== window.top) return;
  const result={ok:false};
  const get=selector=>document.querySelector(selector);
  const count=selector=>document.querySelectorAll(selector).length;
  const check=(value,text)=>{if(!value)throw Error(text);};
  const wait=async (predicate,text)=>{
    const deadline=performance.now()+25000;
    while(!predicate()){
      if(performance.now()>=deadline) throw Error(text+' '+(get('#shell-error')?.textContent || '')+' '+(get('.preview-pane')?.innerText||'').slice(-160));
      await new Promise(r=>setTimeout(r,75));
    }
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'初始化');
    window.navigate('creatures');
    await window.CTWLive.refresh();
    for(const tab of ['其他','怪物']){
      const button=get('[data-creature-tab="'+tab+'"]');
      check(button,'没有'+tab);
      button.click();
      await wait(()=>window.designState.creatureTab===tab&&get('[data-creature-entry-check]:enabled'),'读取'+tab);
      const refresh=get('#main .heading-actions [data-action="refresh"]');
      const busy=[];
      const observer=new MutationObserver(()=>busy.push(refresh.getAttribute('aria-busy')));
      observer.observe(refresh,{attributes:true,attributeFilter:['aria-busy']});
      refresh.click();
      await wait(()=>busy.includes('true')&&refresh.getAttribute('aria-busy')==='false','顶部刷新没有完成 '+tab);
      observer.disconnect();
      result[tab]=count('[data-creature-entry]');
      const checkbox=get('[data-creature-entry-check]:enabled');
      checkbox.click();
      check(count('[data-creature-entry-check]:checked')===1,'没有勾选单项');
      const action=get('[data-v2="creature-operations"]');
      check(!action.disabled&&action.textContent.includes('1'),'未显示批量操作目标数');
      action.click();
      await wait(()=>get('[data-confirm-creatures]'),'批量弹窗');
      check(get('#overlay-root').innerText.includes('地图格'),'确认窗口没有目标坐标');
      get('#overlay-root').replaceChildren();
      get('[data-creature-entry-check]:checked').click();
      check(count('[data-creature-entry-check]:checked')===0,'取消选择失败');
    }
    get('[data-creature-entry-check]:enabled').closest('tr').querySelector('b').click();
    await wait(()=>get('[data-locate-creature]'),'定位入口');
    get('[data-locate-creature]').click();
    await wait(()=>window.designState.page==='map'&&Number.isInteger(window.designState.mapCell?.row),'定位生物');
    result.located=window.designState.mapCell;
    window.navigate('creatures','training');
    await window.CTWLive.refresh();
    await wait(()=>get('[data-live-training-target]')&&get('[data-live-training-equip="helmet"] option:nth-child(3)'),'培养目录');
    result.slots=count('[data-live-training-equip]');
    result.people=count('[data-live-training-target]');
    result.profiles=count('[data-live-training-profile]');
    check(result.slots===8&&result.profiles===0&&get('#outfit-select'),'配装目录异常');
    get('[data-v2="training-select-all"]').click();
    const helmet=get('[data-live-training-equip="helmet"]');
    helmet.selectedIndex=2;
    helmet.dispatchEvent(new Event('change',{bubbles:true}));
    const start=performance.now();
    get('[data-v2="preview-training"]').click();
    await wait(()=>get('[data-v2="apply-training"]:enabled')&&get('.preview-pane .diff-line'),'预览未通过');
    result.previewMs=Math.round(performance.now()-start);
    result.diffs=count('.preview-pane .diff-line');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e.message||e);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
