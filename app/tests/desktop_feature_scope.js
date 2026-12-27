(()=>{
 if(window!==window.top)return;
 const result={ok:false,checks:0};
 const q=s=>document.querySelector(s);
 const all=s=>[...document.querySelectorAll(s)];
 const check=(test,msg)=>{if(!test)throw Error(msg);result.checks++;};
 const input=(el,v)=>{el.value=v;el.dispatchEvent(new Event('input',{bubbles:true}));};
 document.addEventListener('DOMContentLoaded',async()=>{
  try{
    await new Promise(r=>setTimeout(r,0));
    navigate('features');
    const rows=all('.launch-card');
    result.entries=rows.length;
    check(rows.length===Number(q('#launcher-count').textContent),'count');
    check(!q('#ipc-panel,[data-port-status],[data-v2=export-features]'),'internal controls');
    check(!/跨版本|待验证|手动测试/.test(q('#main').innerText),'internal copy');
    check(new Set(rows.map(n=>n.dataset.featureId)).size===rows.length,'duplicates');
    input(q('#feature-search'),'分解');
    check(all('.launch-card').length===1&&!!q('[data-feature-id=dismantle]'),'search');
    q('[data-feature-id=dismantle]').click();
    check(q('#ds-list')&&q('[data-tray-preview]').disabled,'empty selection');
    navigate('features');
    q('[data-reset-features]').click();
    q('[data-feature-group="设置与工具"]').click();
    check(q('[data-feature-id="F070"]'),'update entry');
    q('[data-feature-id="F070"]').click();
    check(q('[data-update-view-root]')&&!q('[data-update-trial]'),'updates');
    q('.top-mode').click();
    check(q('#diagnostic-summary')&&!q('.diag-tools, [data-baseline-check]'),'diagnostics');
    check(!window.__CTW_ERRORS?.length,'page errors');
    result.ok=true;
  }catch(e){result.error=String(e.message||e);}
  document.title='CTW_TEST_RESULT:'+JSON.stringify(result);
 },{once:true});
})();
