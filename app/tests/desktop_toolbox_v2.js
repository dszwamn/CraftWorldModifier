// Opt-in desktop acceptance. Local storage and saved plans use run_desktop's
// disposable profile. All requests that could change the game are forbidden.
(()=>{
  if(window!==window.top)return;
  const r={ok:false,checks:0},q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  let attempted='';
  const fail=e=>String(e?.message||e).slice(0,370);
  const check=(value,msg)=>{if(!value)throw Error(msg);r.checks++};
  const wait=async(f,msg)=>{
    const start=performance.now();
    while(!f()){
      if(performance.now()-start>22000)throw Error(msg+' '+(q('#shell-error')?.innerText||'')+
        (q('#site-conditions')?.innerText||'')+(q('.preview-pane')?.innerText||'').slice(-115));
      await new Promise(next=>setTimeout(next,70));
    }
  };
  const go=async(p,v='')=>{navigate(p,v);await CTWLive.refresh();};
  const click=s=>{const b=q(s);check(!!b&&!b.disabled,s+' disabled');b.click();};
  const change=(s,value)=>{const node=q(s);node.value=value;node.dispatchEvent(new Event('change',{bubbles:true}));};
  const close=()=>click('.dialog-head [data-action=close-dialog]');
  const gameCommands='[data-v2="apply-training"],[data-v2="generate-director"],[data-v2="end-wave"],[data-v2="apply-tech-node"],[data-v2="complete-tech"],[data-library-node=up],[data-library-node=save],[data-native-skill-upgrade],[data-action=confirm-skills]';
  window.addEventListener('click',e=>{
    if(e.target.closest(gameCommands)){
      e.preventDefault();e.stopImmediatePropagation();attempted=e.target.textContent;
    }
  },true);
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'boot');
    const api=window.__TAURI__.core.invoke;
    const status=await api('connection_status',{});
    check(status.connected&&status.writable&&status.world_session&&!status.issue,'world not loaded');
    check(q('.brand b')?.textContent==='打造世界工具箱'&&window.__CTW_LIVE_VERSION==='2.2.0','name/version');
    await go('creatures');
    check(!q('[data-population-plan],[data-action=edit-skills]'),'unexpected roster controls');
    const roster=await api('get_arrival_roster',{});
    check(roster.ok&&roster.count>0&&roster.read_only&&!('target' in roster),'arrival snapshot');
    r.roster=roster.count;
    await go('creatures','training');
    await wait(()=>q('[data-live-training-target]')&&q('select[data-live-training-equip=helmet] option:nth-child(3)'),'loadout data');
    check(all('[data-live-training-equip]').length===8&&!q('[data-live-training-profile],#training-level,[data-v2=edit-skills]'),'only gear');
    const name='验收套装',select='select[data-live-training-equip=helmet]';
    const value=q(select).options[2].value;
    change(select,value);q('#outfit-name').value=name;click('[data-outfit-save]');
    await go('creatures');await go('creatures','training');
    await wait(()=>q('#outfit-select option:nth-child(2)')&&q(select),'saved entry');
    change('#outfit-select',name);
    check(q(select).value===value&&!q('[data-live-training-target]:checked'),'equipment only, no saved identity');
    const selected=all('[data-live-training-target]').slice(0,2).map(e=>e.dataset.liveTrainingTarget);
    for(const id of selected)click('[data-live-training-target="'+id+'"]');
    check(q('[data-v2=apply-training]')&&!q('[data-v2=apply-training]').disabled,'one-click available');
    click('[data-v2=preview-training]');
    await wait(()=>q('.preview-pane .preview-summary'),'preview');
    r.outfit=q('.preview-summary').textContent;
    check(all('.preview-pane h3').length+all('.preview-pane .diff-line').filter(a=>a.textContent.includes('已符合方案')).length===selected.length,'all selected considered');
    check(!q('.preview-pane').textContent.includes('技能'),'preview changes gear only');
    click('[data-outfit-remove]');click('[data-outfit-remove]');
    check(q('#outfit-select').options.length===1,'remove isolated preset');
    await go('items','tech');
    const tree=await api('get_tech_tree',{}),skills=await api('get_skills',{});
    check(tree.ok&&skills.ok&&tree.pid===status.pid,'tech and library');
    r.levels=[];
    for(const [i,name] of ['library_craft','library_healt','library_mana','library_skill'].entries()){
      const idx=tree.nodes.findIndex(n=>n.id===name);
      click('[data-tech-node="'+idx+'"]');
      await wait(()=>q('#library-target')&&!q('[data-library-editor]').hidden,'level '+name+' '+q('.tech-side')?.innerText);
      const value=q('#library-target').valueAsNumber;
      check(value===skills.expected.levels[i]&&tree.nodes[idx].library_level===value,'level mismatch '+name);
      check(q('[data-tech-editor]').hidden&&!q('[data-library-node=save]').disabled,'direct edit controls');
      r.levels.push(value);
    }
    click('[data-v2=edit-skills]');await wait(()=>q('[data-library-fields]'),'global dialog');
    check(all('[data-library-fields] input').length===4,'4 library levels');close();
    await go('world','director');
    click('[data-v2=wave-catalog]');await wait(()=>q('#wave-catalog-component'),'wave catalog');
    const worlds=all('#wave-catalog-component option');
    r.maps=worlds.length;
    for(const opt of worlds){
      change('#wave-catalog-component',opt.value);
      check(all('.wave-guide-values .detail-key').length>0&&all('.wave-catalog-list .detail-key').length>0,'empty rules');
    }
    close();
    click('[data-v2=preview-director]');
    await wait(()=>q('#director-canvas')&&!q('#director-canvas').hidden,'portal grid');
    const canvas=q('#director-canvas'),b=canvas.getBoundingClientRect();
    canvas.dispatchEvent(new MouseEvent('click',{bubbles:true,clientX:b.left+b.width*.52,clientY:b.top+b.height*.33}));
    await wait(()=>q('[data-director-point]'),'manual portal');
    click('[data-scene-review=waves]');
    await wait(()=>q('[data-site-focus]'),'no inspection result');
    r.sites=all('[data-site-focus]').length;
    check(r.sites===all('[data-director-point]').length,'wrong point count');
    click('[data-site-focus="0"]');
    check(!q('#director-site-check'),'focus and close');
    const action=a=>'[data-live-director-preset-action="'+a+'"]';
    click('[data-v2=director-presets]');
    await wait(()=>q(action('save'))&&!q(action('save')).disabled,'presets');
    q('#director-preset-name').value='验收落点';click(action('save'));
    await wait(()=>q('#director-preset-selected')?.value==='验收落点','saved points');
    click(action('load'));
    await wait(()=>!q('#director-canvas').hidden&&q('[data-director-point]')&&!q('[data-live-director-presets]'),'restored map points');
    click('[data-v2=director-presets]');
    await wait(()=>q('#director-preset-selected')?.value==='验收落点','restore preset list');
    q('.portal-more').open=true;click(action('delete'));click(action('delete'));
    await wait(()=>q('#director-preset-selected')?.disabled,'delete');
    close();
    await go('tools');
    check(q('[data-author-qq]')?.textContent==='2941791497'&&q('[data-project-home]')?.href==='https://github.com/dszwamn/CraftWorldModifier','contact');
    check(!document.body.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true})),'native context menu');
    check(!attempted&&!window.__CTW_ERRORS.length,'unexpected action or error');
    check((await api('connection_status',{})).world_session===status.world_session,'world changed');
    r.ok=true;
  }
  window.addEventListener('DOMContentLoaded',()=>run().catch(err=>{r.error=fail(err);}).finally(()=>{
    document.title='CTW_TEST_RESULT:'+JSON.stringify(r);
  }),{once:true});
})();