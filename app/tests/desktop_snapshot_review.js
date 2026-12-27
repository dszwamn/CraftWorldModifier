// Exercise the complete snapshot comparison with an existing backup.
(() => {
  'use strict';
  if (window!==window.top) return;
  const result={ok:false,checks:0};
  const q=selector=>document.querySelector(selector);
  const el=k=>q('#sr-'+k);
  const check=(ok,msg)=>{ if(!ok) throw Error(msg);result.checks++; };
  const wait=async fn=>{
    const start=performance.now();
    while (!fn()) {
      if(performance.now()-start>20000) throw Error('timeout '+(el('message')?.textContent||q('#snapshot-state')?.textContent||''));
      await new Promise(done=>setTimeout(done,80));
    }
  };
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke && window.CTWLive);
    const invoke=window.__TAURI__.core.invoke;
    window.navigate('saves');
    await window.CTWLive.refresh();
    const catalog=await invoke('get_save_manager_catalog');
    const count=()=>document.querySelectorAll('#sr-scroll tbody tr').length;
    let runs=0;
    for(const [i,row] of catalog.slots.entries()){
      if(row.slot!=='slot2') continue;
      const button=q('[data-live-slot="'+i+'"]');
      check(button,'slot not found');
      button.click();
      const snap='20261117T082400Z_manual_9b1614';
      const selector='[data-snapshot-id="'+snap+'"]';
      await wait(()=>q(selector)&& q('#snapshot-target').textContent===row.folder);
      q(selector).click();
      q('[data-v2="compare-snapshot"]').click();
      await wait(()=>el('rehearse') && !el('rehearse').disabled);
      check(el('source').textContent.includes(row.profile),'wrong profile');
      check(el('source').textContent.includes('未记录来源'),'detected legacy source');
      check(q('#snapshot-state').textContent.includes('一致'),'backup verification');
      check(count()===row.files.length,'file count');
      check(!q('#restore-phrase') && !q('[data-save-confirm]'),'unexpected live consent');
      check(q('#snapshot-review').scrollHeight<=q('#snapshot-review').clientHeight+1,'dialog height');
      q('[data-sr="grid"]').click();
      check(count()===80,'grid rows');
      const summary=el('summary').textContent;
      check(summary.includes('前景') && summary.includes('内层'),'grid comparison');
      const first=q('#sr-scroll tbody td').textContent;
      el('next').click();
      check(q('#sr-scroll tbody td').textContent!==first,'pagination');
      el('query').value=first;
      el('query').dispatchEvent(new Event('input',{bubbles:true}));
      check(count()===1 && q('#sr-scroll tbody td').textContent===first,'find cell');
      q('[data-sr="terrain"]').click();
      check(el('summary').textContent.includes('水位') && el('summary').textContent.includes('探索'),'environment diff');
      q('[data-sr="basics"]').click();
      check(el('summary').textContent.includes('对应居民') && el('summary').textContent.includes('项变化'),'daily comparison '+el('summary').textContent);
      el('query').value='法力';
      el('query').dispatchEvent(new Event('input',{bubbles:true}));
      check([...document.querySelectorAll('#sr-scroll tbody tr:not(:has(.empty-state))')].every(row=>row.textContent.includes('法力')),'daily filter');
      q('[data-sr="inventory"]').click();
      check(!el('query').value && count()===80 && el('summary').textContent.includes('库存'),'items');
      q('[data-sr="tech"]').click();
      check(count()>1 && el('summary').textContent.includes('科技'),'technology');
      q('[data-sr="residents"]').click();
      const rosterSummary=el('summary').textContent;
      check(rosterSummary.includes('资料相符')&&rosterSummary.includes('随身物品'),'residents '+rosterSummary);
      const rosterRows=count();
      const firstResident=q('#sr-scroll tbody tr td:first-child')?.textContent.match(/#\d+$/)?.[0];
      if(firstResident){
        el('query').value=firstResident;
        el('query').dispatchEvent(new Event('input',{bubbles:true}));
        check([...document.querySelectorAll('#sr-scroll tbody td:first-child')].every(n=>n.textContent.endsWith(firstResident)),'resident serial search');
      }
      check(q('#snapshot-review').scrollWidth<=q('#snapshot-review').clientWidth+1,'roster dialog fit');
      q('[data-sr="quests"]').click();
      check(el('summary').textContent.includes('任务栏'),'quest comparison '+el('summary').textContent);
      q('[data-sr="fields"]').click();
      check(el('summary').textContent.includes('世界事件')&&el('summary').textContent.includes('项变化'),'event comparison '+el('summary').textContent);
      check(q('#sr-scroll th').textContent==='世界事件','event column');
      check(!q('[data-save-confirm]')&&!el('query').value,'no action or stale search');
      check(q('#snapshot-review').scrollWidth<=q('#snapshot-review').clientWidth+1,'event dialog fit');
      if(q('#sr-scroll tbody tr td:nth-child(2)')){
        const field=q('#sr-scroll tbody tr td:nth-child(2)').textContent;
        el('query').value=field;
        el('query').dispatchEvent(new Event('input',{bubbles:true}));
        check(q('#sr-scroll tbody').textContent.includes(field),'event key search');
      }
      q('[data-sr="rooms"]').click();
      check(el('summary').textContent.includes('逐层吻合')&&el('summary').textContent.includes('未确认归属'),'room comparison '+el('summary').textContent);
      const outline=q('.sd-room');
      check(outline&&!outline.open,'collapsed room evidence');
      outline.querySelector('summary').click();
      check(outline.open&&outline.textContent.includes('固定对象')&&outline.textContent.includes('远处变化'),'room overview');
      check(!outline.querySelector('button,input')&&el('scroll').scrollWidth<=el('scroll').clientWidth+1,'review only, horizontal fit');
      el('query').value=outline.querySelector('b').textContent.split(' ')[0];
      el('query').dispatchEvent(new Event('input',{bubbles:true}));
      check(q('.sd-room')&&!q('.sd-room[open]'),'room by name');
      q('[data-sr="objects"]').click();
      check(el('summary').textContent.includes('对象') && el('summary').textContent.includes('序号'),'object comparison '+el('summary').textContent);
      check(q('#sr-scroll th').textContent==='对象'&&q('#sr-scroll tbody tr td:nth-child(2)'),'object coordinates');
      const pos=q('#sr-scroll tbody tr td:nth-child(2)').textContent;
      el('query').value=pos.replaceAll(' ','');
      el('query').dispatchEvent(new Event('input',{bubbles:true}));
      check(q('#sr-scroll tbody tr td:nth-child(2)')?.textContent===pos,'object coordinate filter');
      check(q('#snapshot-review').scrollHeight<=q('#snapshot-review').clientHeight+1,'object dialog fit');
      check(q('#snapshot-review').scrollWidth<=q('#snapshot-review').clientWidth+1,'horizontal overflow');
      check(!el('world').value.includes('.bak'),'no backup reuse');
      if (!runs) {
        check(!el('retain').checked,'retention opt-in');
        el('rehearse').click();
        check(el('rehearse').disabled,'rehearsal pending');
        await wait(()=>el('message').dataset.tone==='success');
        check(el('message').textContent.includes('未测试游戏加载'),'report');
        check(!q('[data-save-confirm]'),'no restore permission');
        el('refresh').click();
        await wait(()=>!el('rehearse').disabled);
        check(!el('message').dataset.tone&&!el('retain').checked,'old rehearsal');
        el('retain').click();
        check(el('retain').checked&&el('message').innerText.includes('save_projects'),'opt in');
        el('rehearse').click();
        await wait(()=>!el('rehearse').disabled||el('message').dataset.tone==='error');
        check(el('message').dataset.tone==='success'&&el('message').innerText.includes('snapshot-pair-')&&!el('retain').checked,el('message').innerText);
        check(q('#snapshot-review').scrollWidth<=q('#snapshot-review').clientWidth+1,'pair folder fits');
        q('.dialog-head [data-action="close-dialog"]').click();
        q('[data-retained-project]').click();
        q('#sp-choose').click();
        await wait(()=>q('#snapshot-review')&&!el('refresh').disabled);
        check(!el('rehearse')&&!el('retain')&&!q('[data-save-confirm]')&&!q('#restore-phrase'),'archive cannot restore');
        check(el('source').textContent.includes('旧快照未记录来源')&&el('source').textContent.includes('回退'),el('source').textContent);
        check(el('scroll').innerText.includes('恢复副本')&&el('scroll').innerText.includes('回退副本'),'retained labels');
        check(count()===row.files.length,'archived slot file count');
        q('[data-sr="residents"]').click();
        check(el('summary').textContent===rosterSummary&&count()===rosterRows,'archived residents');
        check(el('scroll').innerText.includes('回退副本')&&el('scroll').innerText.includes('恢复副本'),'archived resident headings');
        q('[data-sr="grid"]').click();
        check(el('summary').textContent===summary&&el('scroll').innerText.includes('回退前景'),'same archived grid');
        el('refresh').click();
        await wait(()=>!el('refresh').disabled);
        check(el('summary').textContent===summary&&el('message').textContent.includes('未读取当前槽位'),'rechecked archive');
        q('[data-sr="rooms"]').click();
        check(q('.sd-room')&&el('summary').textContent.includes('未确认归属'),'archived structures');
        result.kept=true;
      }
      q('.dialog-head [data-action="close-dialog"]').click();
      check(!q('#snapshot-review'),'close');
      runs++;
    }
    check(runs>=1,'requires a slot 2 and a legacy backup');
    check(!window.__CTW_ERRORS?.length,'frontend error');
    Object.assign(result,{ok:true,runs});
  }
  document.addEventListener('DOMContentLoaded',()=>{
    run().catch(e=>{result.error=String(e?.message||e).slice(0,210);})
      .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);});
  },{once:true});
})();
