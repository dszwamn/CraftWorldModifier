// Non-writing desktop smoke test. The save browser uses isolated copies.
// No click submits a recipe, item, world switch, shop or map change.
(() => {
  if (window!==window.top) return;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s), n=s=>document.querySelectorAll(s).length;
  const check=(b,label)=>{if(!b)throw Error(label); result.checks++;};
  const wait=async fn=>{
    const started=performance.now();
    while(!fn()){
      if(performance.now()-started>15000)throw Error(result.step+' timeout: '+String(fn).slice(0,140));
      await new Promise(r=>setTimeout(r,70));
    }
    result.checks++;
  };
  const page=async(section,view='')=>{
    result.step=section+'/'+view;
    window.navigate(section,view);
    await window.CTWLive.refresh();
  };
  function input(sel,value){
    const el=q(sel);
    el.value=value;el.dispatchEvent(new Event('input',{bubbles:true}));
  }
  function pager(id,row){
    check(n(row)>0&&n(row)<=50,id+' render limit');
    const range=q('#'+id+'-range').textContent;
    const next=q('#'+id+'-pages [data-list-page="next"]');
    if(next&&!next.disabled){
      next.click();
      check(q('#'+id+'-range').textContent!==range && n(row)<=50,id+' next');
      q('#'+id+'-pages [data-list-page="first"]').click();
      check(q('#'+id+'-range').textContent===range,id+' first');
    }
    result[id]=range;
  }
  async function run(){
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke);
    result.version=window.__CTW_LIVE_VERSION;
    await page('items','hidden');
    await wait(()=>n('[data-hidden-row]'));
    pager('hidden','[data-hidden-row]');
    await page('items','shop');
    await wait(()=>n('[data-shop-product]')===50 && q('#shop-entry-id'));
    check(!q('#shop-entry-name,#cart-total,#procure-recipe-select,[data-live-cart-add]'),'removed procurement');
    result.shop=q('#shop-count').innerText;
    const row=q('[data-shop-product]:nth-child(3)');
    row.click();
    check(q('#shop-entry-id').innerText===row.dataset.shopProduct,'shop select');
    check(!q('#shop-entry-price').disabled && !q('#shop-entry-qty').disabled,'shop editable');
    q('[data-shop-page="1"]').click();
    check(n('[data-shop-product]')===50 && q('#shop-pages').innerText.includes('2 /'),'shop next');
    await page('items','recipes');
    await wait(()=>q('#recipe-filter')&&!q('#recipe-filter').disabled&&n('[data-recipe-name]'));
    input('#recipe-filter','ladder');
    await wait(()=>q('[data-recipe-name="ladder"]'));
    q('[data-recipe-name="ladder"]').click();
    await wait(()=>q('#recipe-output').title==='ladder'&&q('#recipe-output-count:enabled') && q('[data-craft-cell]'));
    const value=q('#recipe-output-count').valueAsNumber;
    const memory=q('[data-v2="save-runtime-recipe"]');
    const file=q('[data-v2="sync-recipe-file"]');
    const live=await window.__TAURI__.core.invoke('get_live_recipe_grid',{recipe_name:'ladder'});
    check(live.ok&&live.output==='ladder'&&value===live.output_count,'quantity from running world');
    result.ladder=[value,live.capacity,live.can_grow,live.growth_mode];
    check(live.can_grow===true&&live.slot_storage===false&&live.growth_mode==='native','native growth available');
    input('#material-filter','wood');
    await wait(()=>q('[data-material-id="wood"]'));
    for (let i=0;i<9;i++){
      if(live.grid[i])continue;
      q('[data-craft-cell="'+i+'"]').click();
      q('[data-material-id="wood"]').click();
      check(!memory.disabled&&memory.textContent.includes('仅应用本局')&&!q('.recipe-main [data-slot-storage]'),'no installation redirect');
    }
    check(n('[data-craft-cell].filled')===9,'all nine editable');
    result.draft=n('[data-craft-cell].filled');
    if(live.capacity<9)check(q('#recipe-notice').innerText.includes('9 格'),'native expansion hint');
    input('#recipe-output-count',value+1);
    check(!memory.hidden&&!memory.disabled&&!file.hidden&&!file.disabled,'independent destinations');
    file.click();
    await wait(()=>q('#recipe-confirm')?.innerText.includes('每次产出'));
    q('.dialog-head [data-action="close-dialog"]').click();
    const final=await window.__TAURI__.core.invoke('get_live_recipe_grid',{recipe_name:'ladder'});
    check(final.revision===live.revision,'cancel kept live recipe');
    await page('world');
    await wait(()=>n('.live-world [data-limit-key] .switch:enabled')===2);
    result.limits=n('.live-world [data-limit-key] .switch:enabled');
    await page('saves');
    await page('saves','maps');
    await wait(()=>q('#saved-load:enabled')&&q('#saved-file option'));
    q('#saved-load').click();
    await wait(()=>q('#saved-canvas:not([hidden])')&&n('[data-grid-mat]'));
    const canvas=q('#saved-canvas');
    const colors=()=>{
      const rgba=canvas.getContext('2d').getImageData(0,0,canvas.width,canvas.height);
      const pixels=new Uint32Array(rgba.data.buffer), shades=new Set();
      for(let i=0;i<pixels.length;i+=13)shades.add(pixels[i]);
      return shades.size;
    };
    for(let i=0;i<6;i++)q('#saved-in').click();
    await wait(()=>colors()>320);
    result.terrain=[q('#saved-fit').innerText,colors(),n('[data-grid-mat]')];
    q('#saved-fit').click();
    await wait(()=>q('#saved-fit').innerText.includes('100%'));
    await page('saves','inventory');
    await wait(()=>n('[data-offline-item]'));
    pager('offline','[data-offline-item]');
    check(!window.__CTW_ERRORS?.length,'script exceptions');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=String(e?.message||e).slice(0,180);
    result.status=q('#recipe-notice,#saved-size,#world-read-status,#shop-entry-status')?.textContent?.slice(0,90);
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
