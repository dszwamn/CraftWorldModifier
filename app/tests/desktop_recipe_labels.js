// Localized display smoke test for the Primal Craft / Wonderwood installation.
// The isolated WebView never clicks a save button or changes the world.
(() => {
  if (window !== window.top) return;
  const result = {ok:false};
  const q = selector => document.querySelector(selector);
  const chinese = value => /[\u3400-\u9fff]/u.test(value || '');
  const check = (ok,msg) => {if (!ok) throw Error(msg);};
  async function wait(test,what) {
    const start=performance.now();
    while(!test()){
      check(performance.now()-start<20000,what);
      await new Promise(resolve=>setTimeout(resolve,60));
    }
  }
  function fill(selector,value){
    const input=q(selector);
    input.value=value;
    input.dispatchEvent(new Event('input',{bubbles:true}));
  }
  function coverage(key, rows, name='name', id='id') {
    const missing=rows.filter(r=>!chinese(r[name]));
    result[key]=[rows.length-missing.length,rows.length];
    if(missing.length) result[key+'Missing']=missing.slice(0,8).map(r=>r[id]);
  }
  async function run() {
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const inventory=await invoke('read_items');
    check(inventory.ok,inventory.error);
    coverage('inventory',inventory.items,'name_cn','name_en');
    const shop=await invoke('get_procurement_catalog',{include_all:true});
    check(shop.ok,shop.error);
    coverage('shop',shop.rows);
    window.navigate('items','hidden');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-hidden-row] b'),'hidden list');
    const hidden=Array.from(document.querySelectorAll('[data-hidden-row]'),row=>({
      id:row.querySelector('small.mono').textContent, name:row.querySelector('b').textContent
    }));
    coverage('hidden',hidden);
    for(const [id,label] of [['copper','铜'],['block_leaf_fruits_jungles','果实灌木丛'],['primal_bronze_sword','青铜剑']]){
      const entry=inventory.items.find(r=>r.name_en===id);
      check(entry?.name_cn===label,'inventory '+id);
      if(hidden.some(r=>r.id===id)) check(hidden.find(r=>r.id===id).name===label,'hidden '+id);
    }
    const data=await invoke('get_recipe_editor_catalog');
    check(data.ok,data.error);
    coverage('recipes',data.recipes);
    coverage('materials',data.materials);
    coverage('ingredients',data.recipes.flatMap(row=>row.ingredients));
    coverage('stations',data.recipes.filter(row=>row.craft_need),'craft_need_name','craft_need');
    window.navigate('items','recipes');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-recipe-key]') && q('[data-craft-cell]'),'recipe editor');
    result.samples={};
    for(const id of ['Additional_warehouse_hl','Ent-mushroom_tree','Fishborn_statue_01','Gate_Jormund','Gate_main',"New_Year's_shelf",'primal_wooden_bucket']){
      fill('#recipe-filter',id);
      const row=q('#recipe-rows .active');
      check(row?.dataset.recipeName===id,'missing '+id);
      const label=q('.recipe-main-head h2').textContent;
      check(chinese(label) && row.textContent.includes(label),'recipe '+id);
      check(q('#recipe-output').textContent.startsWith(label+' × ') && q('#recipe-output').title===id,'output '+id);
      result.samples[id]=label;
    }
    await wait(()=>Array.from(document.querySelectorAll('.craft-cell b')).some(el=>el.textContent==='燧石'),'flint in grid');
    fill('#recipe-filter','青铜剑');
    check(q('#recipe-rows .active')?.dataset.recipeName==='primal_bronze_sword','Chinese recipe search');
    fill('#material-filter','蜥蜴人雕像');
    check(q('[data-material-id="Fishborn_statue_01"]')?.textContent.includes('蜥蜴人雕像'),'Chinese material search');
    check(!Object.keys(result).some(key=>key.endsWith('Missing')),'untranslated items');
    result.ok=true;
  }
  window.addEventListener('DOMContentLoaded',()=>{
    run().catch(e=>result.error=String(e)).finally(()=>document.title='CTW_TEST_RESULT:'+JSON.stringify(result));
  },{once:true});
})();
