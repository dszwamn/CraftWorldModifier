(() => {
  'use strict';
  if(window!==window.top)return;
  const outcome={ok:false,checks:0,controlled:true};
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)];
  const check=(v,name)=>{if(!v)throw Error(name);outcome.checks++;};
  function change(el,value,type='change'){
    el.value=value;el.dispatchEvent(new Event(type,{bubbles:true}));
  }
  async function wait(test,label){
    const start=performance.now();
    while(!test()){
      if(performance.now()-start>30000)throw Error(label+' '+(q('#rh-summary')||q('#sr-status')||q('#rs-count'))?.textContent);
      await new Promise(r=>setTimeout(r,40));
    }
  }
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke&&window.CTWLive,'load');
    const {source,room,serial,cells,total}=window.__surveySample;
    window.navigate('saves','maps');await CTWLive.refresh();
    await wait(()=>q('#saved-survey')?.offsetWidth,'entry');
    check(!q('#room-survey')&&!q('#sr-recent'),'closed until requested');
    q('#saved-survey').click();
    await wait(()=>q('#room-survey[aria-busy=false]'),'screen');
    check(all('#rs-rows article').length===total,q('#rs-count').textContent);
    check(!q('#rs-rows details[open]'),'collapsed results');
    check(q('#rs-rows article')?.dataset.kind==='added','new layers shown first');
    change(q('#rs-scope'),'added');
    const find=()=>all('#rs-rows article').find(a=>a.querySelector('strong').title===source.profile&&
        a.querySelector('strong').textContent.startsWith('槽位 '+source.slot.slice(4)+' · ')&&
        a.querySelector('strong').textContent.includes(' / '+source.file));
    const choice=find();
    check(choice,'specific source and slot');
    choice.querySelector('summary').click();
    check(choice.querySelector('details').open&&choice.textContent.includes('填入 '+cells+'、')&&
      choice.textContent.includes('固定位置新增 1'),'both layers and one object');
    change(q('#rs-find'),'missing_world','input');
    check(!q('[data-rs-open]'),'no spurious match');
    change(q('#rs-find'),source.slot+' '+source.file,'input');
    check(find(),'source search');
    check(q('#room-survey').scrollWidth<=q('#room-survey').clientWidth+1,'dialog fits');
    find().querySelector('button').click();
    await wait(()=>q('#rh-scope:enabled')||q('#rh-summary.gold')||q('#sr-status.gold')||q('#rs-count.gold'),'jump');
    check(q('#rh-scope:enabled'),(q('#rh-summary')||q('#sr-status')||q('#rs-count')).textContent);
    check(q('#saved-stamp').title===source.sha256&&q('#saved-file').value===source.file,'world identity');
    check(q('#rh-scope').value==='added','new records filter');
    change(q('#rh-query'),'#'+serial,'input');
    const exact=q('[data-rh-room="'+room+'"]');
    check(exact&&all('[data-rh-room]').length===1,'locate by serial');
    exact.click();
    check(!q('#sr-recent')&&q('#sr-list .active')?.dataset.srRoom===String(room),'exact registration');
    check(!q('[data-sr-pick]:checked')&&!q('.sr-added')&&q('#sr-backup:enabled'),'no automatic choice');
    check(!window.__CTW_ERRORS?.length,'no uncaught errors');
    Object.assign(outcome,{ok:true,total,serial,cells});
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{outcome.error=String(e?.message||e).slice(0,300);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(outcome);}),{once:true});
})();
