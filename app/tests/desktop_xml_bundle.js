// Drive the three editors, one event rehearsal and the shared picker. The Rust
// harness owns the temporary application profile and checks output bytes.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)];
  const result={ok:false,checks:0};
  const message=()=>q('#xb-status,#mx-status,#sx-status,#rc-status,#wc-status')?.textContent||'';
  const check=(v,name)=>{if(!v)throw Error(name+' '+message());result.checks++;};
  const wait=async(fn,name)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>18000)throw Error(name+' '+message());
      await new Promise(done=>setTimeout(done,60));
    }
  };
  const close=()=>q('.dialog-head [data-action="close-dialog"]').click();
  const fits=()=>all('.dialog,#xml-bundle,.xb-line,.rc-line,.mx-actions,.sx-actions,.dialog .btn').every(e=>
    !e.clientWidth||e.scrollWidth<=e.clientWidth+1&&e.scrollHeight<=e.clientHeight+1);
  const upload=(selector,docs)=>{
    const transfer=new DataTransfer();
    docs.forEach((d,i)=>transfer.items.add(new File([JSON.stringify(d)],'p'+i+'.json',{type:'application/json'})));
    const input=q(selector);input.files=transfer.files;input.dispatchEvent(new Event('change',{bubbles:true}));
  };
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke&&window.CTWLive,'init');
    const invoke=window.__TAURI__.core.invoke;
    const select=async(page,view,button)=>{
      window.navigate(page,view);
      await window.CTWLive.refresh();
      await wait(()=>q(button)&&!q(button).disabled,'ready '+button);
      q(button).click();
    };
    const recipe=(await invoke('get_recipe_editor_catalog')).recipes.find(r=>r.editable&&r.file.startsWith('data/'));
    const recipeRow=await invoke('get_recipe_editor_recipe',{recipe_name:recipe.id,recipe_key:recipe.key});
    const after=[...recipeRow.grid];
    after[0]=after[0]==='wood'?'':'wood';
    const shop=(await invoke('get_shop_copy_catalog')).rows.find(r=>r.id==='iron'&&r.file==='data/craft_resources.xml'&&r.before.price>0&&r.before.pack);
    const spells=(await invoke('get_magic_copy_catalog')).rows;
    const spell=spells.find(r=>r.item==='mfireball'&&r.file==='data/items.xml');
    const before=spell.fields.find(f=>f.name==='healt').value;
    const base=({file,index,file_revision})=>({file,index,file_revision});
    const editor=async(name,change)=>{
      const r=await invoke('preview_'+name+'_copy',{changes:[change],document:null});
      check(r.ok&&r.verified_rollback,name+' '+r.error);
      return r.document;
    };
    const docs=[
      await editor('recipe',{...base(recipeRow),id:recipeRow.id,before:recipeRow.grid,after}),
      await editor('shop',{...base(shop),id:shop.id,before:shop.before,after:{...shop.before,price:0,pack:shop.before.pack===7?8:7}}),
      await editor('magic',{...base(spell),item:spell.item,spell:spell.spell,field:'healt',before,after:'-2.25'})
    ];
    const actions=[
      ['items','recipes','[data-rc-open]','rc','file'],
      ['items','shop','[data-shop-copy]','sx','upload'],
      ['magic','','[data-magic-copy]','mx','upload']
    ];
    for(const [i,[page,view,button,prefix,file]] of actions.entries()){
      await select(page,view,button);
      const el=k=>q('#'+prefix+'-'+k);
      await wait(()=>el('import')&&!el('import').disabled,'load '+prefix);
      check(el('bundle').disabled,'cannot stage before review');
      upload('#'+prefix+'-'+file,[docs[i]]);
      await wait(()=>!el('import').disabled,'import '+prefix);
      check(!el('bundle').disabled&&fits(),'stage '+prefix);
      el('bundle').click();
      check(el('bundle').textContent==='查看整合'&&message().includes('共 '+(i+1)+' 类'),'session '+prefix);
      close();
    }
    await select('tools','data','[data-xml-bundle]');
    const el=k=>q('#xb-'+k);
    const ready=()=>wait(()=>el('import')&&!el('import').disabled,'bundle ready');
    const click=async key=>{check(!el(key).disabled,'enabled '+key);el(key).click();await ready();};
    check(el('total').textContent==='3 类 · 3 份 XML'&&el('export').disabled&&el('recover').disabled&&fits(),'initial');
    check(!q('.xb-diff'),'details opt in');
    for(const button of all('#xb-list summary'))button.click();
    check(all('.xb-diff').length===3&&all('.xb-diff span').length===4&&fits(),'differences');
    q('[data-xb-remove]').click();
    check(all('#xb-list article').length===2,'remove');
    el('undo').click();el('redo').click();el('undo').click();
    check(all('#xb-list article').length===3,'undo and redo');
    upload('#xb-upload',[docs[0]]);await ready();
    check(message().includes('重复')&&el('export').disabled&&all('#xb-list article').length===3,'duplicate keeps existing');
    await click('review');
    check(message().includes('已核对 3 类')&&!el('export').disabled,'preview');
    const rehearsal=await invoke('rehearse_pandora_events',{event_key:'airborne_assault',expected:null});
    check(rehearsal.ok&&rehearsal.steps[0].document?.project?.format==='ctw-pandora-copy/1','event preset');
    docs.push(rehearsal.steps[0].document);
    el('clear').click();check(el('export').disabled&&el('review').disabled,'invalidate');
    upload('#xb-upload',[...docs].reverse());await ready();
    check(!el('export').disabled&&all('#xb-list strong').map(e=>e.textContent).join(',')==='配方,商店,法术,潘多拉','independent import order');
    check(el('total').textContent==='4 类 · 4 份 XML'&&fits(),'four categories');
    const catalog=await invoke('get_rate_copy_catalog');
    const choices=catalog.rows.filter(r=>r.file===shop.file&&r.id==='iron'&&r.field==='craft'||
      r.file===spell.file&&r.id==='mexplosion'&&r.field==='explosion_radius')
      .map(({name,...r})=>({...r,value:'2',fixed:false}));
    check(choices.length===2,'two shared files');
    const rates=await invoke('preview_rate_copy',{choices});
    check(rates.ok&&rates.document.project.fields===2,'rate preview');
    const explosion=spells.find(r=>r.item==='mexplosion'&&r.file===spell.file);
    const collision=await editor('magic',{...base(explosion),item:explosion.item,spell:explosion.spell,field:'radius',before:'2',after:'5'});
    const conflict=await invoke('preview_xml_bundle',{documents:[rates.document,collision].map(d=>JSON.stringify(d))});
    check(!conflict.ok&&conflict.error.includes('倍率'),'conflicting radius blocked');
    docs.push(rates.document);
    el('clear').click();upload('#xb-upload',[...docs].reverse());await ready();
    check(el('total').textContent==='5 类 · 4 份 XML'&&!el('export').disabled&&
      message().includes('2 份已合并')&&fits(),'rate integration and physical file count');
    close();
    await select('world','director','[data-v2="wave-catalog"]');
    await wait(()=>q('#wave-catalog-copy:enabled'),'wave directory');
    const wc=k=>q('#wc-'+k);
    const waveReady=()=>wait(()=>wc('source')?.options.length>1&&!q('#wave-copy').inert,'wave draft');
    q('#wave-catalog-copy').click();await waveReady();
    const set=(node,value,type='input')=>{
      node.value=value;node.dispatchEvent(new Event(type,{bubbles:true}));
    };
    const entry=field=>q('[data-parameter="'+field+'"] input');
    check(wc('source').value.includes('Highland')&&wc('stage').disabled,'selected component');
    set(entry('interval_days'),'4');
    set(wc('source'),'data/Components/PrimalCraft/MonstersWaves.xml','change');
    set(entry('portal_min_distance'),'60');
    wc('review').click();await waveReady();
    check(wc('stage').disabled&&message().includes('最小距离'),'distance ordering');
    set(entry('portal_min_distance'),'22');
    set(entry('population'),'11.25');
    set(wc('source'),'data/wave.xml','change');
    set(entry('count'),'5');
    set(entry('weight'),'2.5');
    check(wc('total').textContent==='草稿 5 项'&&fits(),'across wave files');
    wc('review').click();await waveReady();
    check(!wc('stage').disabled&&all('[data-edited]').length===5&&message().includes('3 份 XML'),'review wave choices');
    wc('stage').click();check(wc('stage').textContent==='查看整合','wave stage');
    wc('stage').click();await ready();
    check(el('total').textContent==='6 类 · 7 份 XML'&&el('export').disabled&&fits(),'six-project bundle');
    await click('review');
    check(!el('export').disabled&&message().includes('2 份已合并'),'six-project preview');
    const stale=await invoke('export_xml_bundle',{documents:docs.map(d=>JSON.stringify(d)),revision:'0'.repeat(64)});
    check(!stale.ok&&stale.read_only,'bad revision');
    await click('export');
    check(message().includes('xml-project.json')&&message().includes('plans')&&el('export').disabled&&!el('recover').disabled&&fits(),'export pair');
    el('clear').click();close();
    await select('tools','data','[data-xml-bundle]');
    check(!q('#xb-list article')&&el('recover').disabled,'new workspace');
    await click('open');
    check(message().includes('均一致')&&all('#xb-list article').length===6&&message().includes('2 份已合并'),'reopen');
    q('[data-xb-resume="5"]').click();await waveReady();
    check(wc('stage').textContent==='查看整合'&&all('[data-edited]').length===5&&fits(),'wave resume');
    wc('back').click();await ready();
    q('[data-xb-resume]').click();
    const ry=k=>q('#ry-'+k);
    await wait(()=>ry('group')?.value==='draft'&&!q('#rate-copy').inert,'open saved rates');
    check(ry('count').textContent==='草稿 2 项'&&ry('bundle').textContent==='查看整合'&&fits(),'imported rates');
    q('[data-ry] input').click();ry('commit').click();ry('review').click();
    await wait(()=>!q('#rate-copy').inert,'recheck one rate');
    check(ry('bundle').textContent==='更新暂存'&&ry('count').textContent==='草稿 1 项','changed rates');
    ry('bundle').click();ry('bundle').click();
    check(el('total').textContent==='6 类 · 7 份 XML'&&el('recover').disabled,'changed plan separates archive');
    await click('review');
    check(message().includes('1 份已合并')&&!el('export').disabled,'one shared XML after edit');
    el('undo').click();
    check(!el('recover').disabled&&el('export').disabled,'restored archive after undo');
    q('[data-xb-resume]').click();
    await wait(()=>ry('resume')&&!ry('resume').hidden&&!q('#rate-copy').inert,'conflicting draft');
    check(ry('count').textContent==='草稿 1 项'&&ry('status').textContent.includes('不同'),'uncommitted retained');
    ry('resume').click();await wait(()=>!q('#rate-copy').inert,'restore draft');
    check(ry('count').textContent==='草稿 2 项'&&ry('resume').hidden,'load staged plan');
    ry('undo').click();check(ry('count').textContent==='草稿 1 项','restore previous draft');
    ry('back').click();
    check(!el('recover').disabled,'recovery after closing editor');
    await click('review');
    check(!el('recover').disabled&&!el('export').disabled&&message().includes('与本机核对一致'),'rechecked and recoverable');
    await click('recover');
    check(message().includes('已另存 7 份原件')&&fits(),'recover');
    check(!window.__CTW_ERRORS?.length,'script errors');
    result.projects=all('#xb-list article').length;result.fields=4+docs[3].project.fields+docs[4].project.fields+5;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.stack||e).slice(0,330);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
