// Uses the actual desktop bridge on an already loaded world. Only inspect
// widgets, pick preview cells, and close dialogs. No actions are submitted.
(()=>{
  if(window!==window.top)return;
  const report={ok:false,checks:0};
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  const check=(v,label)=>{if(!v)throw Error(label);report.checks++;};
  const prohibited='[data-vital-lock],.lock-strip .switch,[data-live-wave-time],[data-live-director-confirm],'+
    '[data-v2="generate-director"],[data-v2="wave-plus"],[data-v2="wave-lock"],[data-v2="end-wave"],[data-speed],[data-time]';
  let blocked=false;
  window.addEventListener('click',e=>{
    if(!e.target.closest?.(prohibited))return;
    e.preventDefault();e.stopImmediatePropagation();blocked=true;
  },true);
  async function wait(fn,label){
    const at=performance.now();
    while(!fn()){
      if(performance.now()-at>15000)throw Error(label+' · '+(q('#director-empty')?.textContent||''));
      await new Promise(r=>setTimeout(r,65));
    }
    check(true,label);
  }
  const screen=async(p,v='')=>{
    navigate(p,v);await CTWLive.refresh();
    check(!all('button').some(n=>n.textContent.includes('试算')),p+'/'+v+' retired controls');
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.navigate,'app ready');
    check(window.__CTW_LIVE_VERSION==='2.0.0','version');
    await screen('basics');
    check(q('.side-tools > span')?.textContent==='版本 '+window.__CTW_LIVE_VERSION,'build label');
    await wait(()=>q('.basics-bottom [aria-label="锁定游戏时刻"]:enabled'),'clock');
    check(!q('.secondary-nav [data-view="rules"]')&&all('.inline-lock .switch').length===8,'distributed');
    check(all('.resource-card .inline-lock').length===4&&q('.speed-row [aria-label="锁定游戏速度"]'),'cards');
    report.time=q('#time-clock').textContent;
    await screen('creatures');
    await wait(()=>all('[data-vital-lock]:enabled').length===2&&q('#dwarf-body [data-dwarf]'),'dwarves');
    report.residents=all('#dwarf-body [data-dwarf]').length;
    q('[data-creature-tab="宠物"]').click();
    await wait(()=>q('[data-pet-panel]')&&q('[data-go="creatures"][data-view="pets"].active'),'pet navigation');
    check(!q('[data-v2="creature-operations"]')&&!q('[data-vital-lock]'),'no stale actions');
    q('[data-go="creatures"][data-view=""]').click();
    await wait(()=>q('[data-creature-tab="矮人"].active')&&q('#dwarf-body [data-dwarf]'),'return');
    await screen('items');
    const readyArt=node=>node.shadowRoot?.querySelector('img')?.naturalWidth>0;
    await wait(()=>all('#items-body [data-item-art]').some(readyArt),'local item imagery');
    const picture=all('#items-body [data-item-art]').find(readyArt);
    const key=report.item=picture.dataset.itemArt, before=q('#items-body [aria-selected="true"]')?.dataset.item;
    picture.click();
    await wait(()=>q('.item-image-dialog[open]')&&readyArt(q('.item-image-dialog [data-item-art]')),'enlargement');
    check(q('.item-image-dialog [data-item-art]').dataset.itemArt===key&&q('#items-body [aria-selected="true"]')?.dataset.item===before,'same item');
    q('.item-image-dialog button').click();
    await wait(()=>!q('.item-image-dialog'),'closed image');
    await screen('world','director');
    const countdown=q('[data-v2="wave-time"]');
    if(!countdown.disabled&&!countdown.hidden){
      countdown.click();
      await wait(()=>q('#wave-time-seconds')&&q('#wave-time-minutes'),'separate fields');
      const seconds=Number(q('#wave-time-seconds').value);
      check(Number.isInteger(seconds)&&seconds>=0&&seconds<=59,'valid seconds');
      report.timer=[+q('#wave-time-minutes').value,seconds];
      q('.dialog [data-action="close-dialog"]').click();
    }
    q('[data-v2="preview-director"]').click();
    await wait(()=>q('#director-canvas')&&!q('#director-canvas').hidden,'map loaded');
    const canvas=q('#director-canvas'),terrain=q('#director-terrain');
    check(terrain&&!terrain.hasAttribute('data-fallback'),terrain?.textContent||'terrain');
    report.map=q('#director-surface').textContent;
    const data=canvas.getContext('2d').getImageData(0,0,canvas.width,canvas.height).data;
    report.colors=new Set(new Uint32Array(data.buffer)).size;
    check(report.colors>20,'terrain colors');
    q('#director-zoom-in').click();
    await wait(()=>parseFloat(q('#director-zoom').textContent)>100,'zoom');
    const b=canvas.getBoundingClientRect();
    const click=()=>canvas.dispatchEvent(new MouseEvent('click',{bubbles:true,clientX:b.left+b.width*.48,clientY:b.top+b.height*.33}));
    click();
    check(q('#director-strategy').value==='手动选点'&&state.portalPreview.length===1,'automatic to manual');
    report.point=state.portalPreview[0].slice();
    click();
    check(!state.portalPreview.length,'remove point');
    q('#director-fit').click();
    await wait(()=>parseFloat(q('#director-zoom').textContent)===100,'reset');
    await screen('world','pandora');
    check(q('.event-director [aria-label="锁定潘多拉倒计时"]'),'pandora');
    await screen('world','rates');await screen('world');await screen('magic','portals');
    check(!window.__CTW_ERRORS?.length&&!blocked,'write attempt or JS errors');
    report.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{report.error=String(e?.message||e).slice(0,320)})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(report)}),{once:true});
})();
