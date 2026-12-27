// Real UI and disk round trip against the temporary save roots.
(() => {
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),sp=k=>q('#sp-'+k),sv=k=>q('#sv-'+k),ss=k=>q('#ss-'+k);
  const out={ok:false,checks:0};
  const detail=()=>[ss('message'),sp('status'),q('#sb-choose [role=status]')].find(Boolean)?.textContent||'';
  const check=(pass,label)=>{if(!pass)throw Error(label+' '+detail());out.checks++;};
  const wait=async(fn,label)=>{
    const t=performance.now();
    while(!fn()){
      if(performance.now()-t>15000)throw Error(label+' '+detail());
      await new Promise(done=>setTimeout(done,55));
    }
  };
  const change=(e,v,event='change')=>{e.value=String(v);e.dispatchEvent(new Event(event,{bubbles:true}));};
  const fits=()=>{
    const clipped=[...document.querySelectorAll('.dialog,.sp-line,.sb-row,.dialog .btn,#sv-scroll')].filter(n=>
      n.clientWidth&&(n.scrollWidth>n.clientWidth+1||n.id!=='sv-scroll'&&n.scrollHeight>n.clientHeight+1));
    if(clipped.length)out.clipped=clipped.map(n=>[n.id||n.className,n.clientWidth,n.scrollWidth,n.clientHeight,n.scrollHeight]);
    return !clipped.length;
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const slots=(await invoke('get_save_manager_catalog')).slots;
    let chosen;
    for(const s of slots.slice().sort((a,b)=>Number(b.slot==='slot4')-Number(a.slot==='slot4'))){
      const d=await invoke('get_offline_save_data',{profile:s.profile,slot:s.slot,file:'game1.sav',include_zero:true});
      if(!d.ok||!d.technology?.length)continue;
      const source={profile:s.profile,slot:s.slot,file:d.file,sha256:d.sha256};
      const r=await invoke('plan_saved_health',{source,changes:[],action:null});
      if(!r.ok)continue;
      const {rows}=r.animals;
      const pick=k=>rows.find(p=>p.field===k&&p.hp>0&&(k!=='pet_hp'||p.hp<p.max_hp));
      const pet=pick('pet_hp'),monster=pick('monster_hp'),other=pick('animal_hp');
      if(!monster||!other)continue;
      if(pet||!chosen)chosen={source,pet,monster,other,size:rows.length};
      if(pet)break;
    }
    check(chosen,'need two categories');
    const {source,pet,monster,other,size}=chosen;
    const targets=[pet,monster,other].filter(Boolean);
    window.navigate('basics');await window.CTWLive.refresh();
    q('[data-action=basic-copy]').click();await wait(()=>q('#sb-source:enabled'),'picker');
    const select=q('#sb-source'),opt=[...select.options].find(o=>o.title===source.profile&&
      o.text.startsWith('槽位 '+source.slot.slice(4)+' ·')&&o.text.includes(source.file));
    check(opt&&select.value==='','unselected');
    change(select,opt.value);q('#sb-choose .primary').click();
    await wait(()=>q('#sb-animals:enabled'),'editor');
    check(!sv('panel')&&sp('check').disabled,'manual entry');
    const press=async el=>{
      check(el&&!el.disabled,'available button');
      el.click();await wait(()=>q('#sp-basics:enabled'),'response');
    };
    await press(q('#sb-animals'));
    check(sv('apply')?.disabled&&sv('scope').value==='picked','loaded, no auto-apply');
    check(fits(),'fits');
    if(pet){
      q('.dialog [data-action=close-dialog]').click();
      const index=slots.findIndex(s=>s.slot===source.slot&&s.profile===source.profile);
      window.navigate('saves');await window.CTWLive.refresh();
      const target='[data-live-slot="'+index+'"]';
      await wait(()=>q(target),'current slot');q(target).click();window.navigate('saves','inventory');
      await wait(()=>q('#offline-residents:enabled'),'resident list');
      q('#offline-residents').click();await wait(()=>q('#srd-world-records:enabled'),'inhabitants');
      q('#srd-world-records').click();await wait(()=>q('#si-health:not([hidden])'),'census');
      check(q('#si-world').title===source.sha256&&fits(),'same census');
      if(pet.serial===300655){
        const house=q('[data-si-link="285623"][data-si-kind="houses"]');
        check(house&&q('#si-totals').textContent.includes('双向关联 1'),'reciprocal references');
        house.click();
        check(q('#si-find').value==='#285623'&&q('#si-kind').value==='houses'&&fits(),'locate house');
        q('[data-si-link="300655"][data-si-kind="pets"]').click();
        check(q('#si-kind').value==='pets'&&q('#si-find').value==='#300655'&&document.querySelectorAll('[data-si-diff=true]').length===2,'same pet in two cells');
      }
      q('#si-health').click();await wait(()=>sv('apply')||sp('status')?.classList.contains('gold'),'direct health');
      check(sv('apply')?.disabled&&q('[data-sv-id="'+pet.serial+'"]')&&fits(),'direct link to same pet');
    }
    const basics=[];
    for(const row of targets){
      q('[data-sv-kind="'+row.field+'"]').click();
      check(sv('apply').disabled&&sv('scope').value==='picked','start empty');
      change(sv('query'),'#'+row.serial,'input');
      const box=q('[data-sv-id="'+row.serial+'"]');
      check(box&&!box.disabled&&!box.checked&&fits(),'specific identified row');
      box.click();
      check(!sv('apply').disabled&&sv('goal').textContent.includes('调整 1 条'),'one selected');
      await press(sv('apply'));
      basics.push({serial:row.serial,field:row.field,before:row.hp,after:row.field==='pet_hp'?row.max_hp:0});
      check(q('#sb-list')?.textContent.includes(basics.length+' 项')&&sv('apply').disabled&&fits(),'drafted '+row.field);
    }
    q('#sb-list').click();
    const reset=q('[data-sb="monster_hp"][data-op="reset"]');
    check(Number(reset?.dataset.person)===monster.serial,'specific reset');
    await press(reset);
    check(!q('[data-sb="monster_hp"]')&&q('[data-sb="animal_hp"]'),'reset limited to monster');
    sp('undo').click();check(q('[data-sb="monster_hp"]'),'undo');
    sp('redo').click();check(!q('[data-sb="monster_hp"]'),'redo');
    sp('undo').click();q('#sb-list').click();
    q('#sb-animals').click();check(q('#sb-person')&&!sv('panel'),'daily editor');
    await press(q('#sb-animals'));
    check(q('#sb-list').textContent.includes(basics.length+' 项')&&fits(),'kept when re-opening');
    const r=await invoke('preview_save_project',{source,plan:{technology:[],inventory:null,map:null,basics},document:null});
    check(r.ok&&r.verified_rollback&&r.project.plan.basics.length===basics.length,'direct preview '+r.error);
    await press(sp('check'));
    check(!sp('trial').hidden&&!sp('trial').disabled&&fits(),'checked before creating');
    sp('trial').click();
    const ready=async()=>{await wait(()=>q('#ss-back:enabled'),'slot');check(!ss('message').classList.contains('gold')&&fits(),'slot state');};
    const sha=()=>q('#ss-table [data-focus] code')?.title;
    await ready();check(sha()===source.sha256,'original');
    for(const stage of [0,1]){
      if(stage){ss('next').click();await ready();check(sha()===r.project.copy_sha256,'verified digest');}
      ss('inspect').click();await ready();
      check(q('#sc-back')&&document.querySelectorAll('[data-sc-state="'+(1-stage)+'"]').length===targets.length&&fits(),
        'inspect '+stage+' '+q('#sc-totals')?.textContent);
      q('#sc-back').click();
    }
    ss('undo').click();await ready();check(sha()===source.sha256&&ss('undo').disabled,'reverted');
    ss('back').click();check(q('#sp-trial:enabled')&&fits(),'return');
    check(!window.__CTW_ERRORS?.length,'script errors');
    Object.assign(out,{ok:true,slot:source.slot,file:source.file,source:source.sha256,copy:r.project.copy_sha256,
      size,basics,injured:!!pet});
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{out.error=String(e?.message||e).slice(0,400);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(out);}),{once:true});
})();
