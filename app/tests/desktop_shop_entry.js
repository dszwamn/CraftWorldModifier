// Opt-in WebView2 check. Exercise the page, verify live values and restore the selected item.
(() => {
  if (window !== window.top) return;
  const result = {ok:false};
  const q = selector => document.querySelector(selector);
  async function run() {
    const invoke = window.__TAURI__.core.invoke;
    window.navigate('items','shop');
    await window.CTWLive.refresh();
    const catalog = await invoke('get_procurement_catalog',{include_all:true});
    const row = catalog.rows?.find(r=>r.price<100000000 && r.pack<1000000);
    if (!catalog.ok || !catalog.world_session || !row) throw Error('未取得本局商品');
    const id = row.id, source = {pid:catalog.pid,world_session:catalog.world_session};
    const search = q('#shop-filter'), save = q('[data-live-shop-entry-save]');
    if (!search || !save || q('#shop-entry-name') || document.querySelectorAll('[data-shop-product]').length>50)
      throw Error('商店目录或商品编辑栏异常');
    search.value=id;
    search.dispatchEvent(new Event('input',{bubbles:true}));
    const selected = Array.from(document.querySelectorAll('[data-shop-product]')).find(n=>n.dataset.shopProduct===id);
    selected?.click();
    const price=q('#shop-entry-price'), qty=q('#shop-entry-qty');
    if (save.disabled || q('#shop-entry-id')?.textContent!==id || price.valueAsNumber!==row.price || qty.valueAsNumber!==row.pack)
      throw Error('选中商品与当前标价不一致');
    const before={price:row.price,qty:row.pack}, target={price:row.price+1,qty:row.pack+1};
    const matches=(value,wanted)=>value?.price===wanted.price && value?.qty===wanted.qty;
    const read=async()=>{
      const detail=await invoke('get_shop_entry',{name_en:id});
      if (!detail?.ok || detail.pid!==source.pid || detail.id!==id.toLowerCase()) throw Error('无法核对商品');
      return detail;
    };
    if (!matches(await read(),before)) throw Error('商品已变化');
    result.id=id; result.before=before; result.target=target;
    price.value=target.price;
    qty.value=target.qty;
    try {
      save.click();
      const started=performance.now();
      while(save.disabled && save.isConnected && performance.now()-started<18000)
        await new Promise(done=>setTimeout(done,60));
      if (save.disabled || !q('#shop-entry-status')?.textContent.includes('已更新并回读') ||
          !matches(await read(),target)) throw Error('商品写入或回读失败');
    } finally {
      // The backend compares the complete world and target values before restoring.
      const current=await read();
      if (matches(current,target)) {
        const restored=await invoke('modify_shop_entry',{name_en:id,...before,expected:{...source,...target}});
        if (!restored?.ok || !restored.verified || restored.id!==id.toLowerCase() ||
            restored.pid!==source.pid || restored.world_session!==source.world_session ||
            !matches(restored.before,target) || !matches(restored.after,before) || !matches(await read(),before))
          throw Error(restored?.error || '商品恢复校验失败');
        result.after=restored.after;
      } else if (!matches(current,before)) throw Error('商品已被更改，未覆盖新值');
    }
    await window.CTWLive.refresh();
    result.ok=!!result.after && price.valueAsNumber===before.price && qty.valueAsNumber===before.qty;
    if (!result.ok) throw Error('目录未恢复原值');
  }
  window.addEventListener('DOMContentLoaded', () => {
    run().catch(error => {result.error = String(error);})
      .finally(() => {document.title = 'CTW_TEST_RESULT:' + JSON.stringify(result);});
  }, {once:true});
})();
