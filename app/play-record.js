// Disk observations only annotate the panel. They never supply a command
// target, restore an automatic rule, or override a live identity.
window.CTWPlayRecord = ({invoke,dialog,escape,petName,events}) => {
  const panels = new Map();
  const serial = n => Number.isSafeInteger(n) && n>0;
  const token = s => typeof s==='string' && /^[a-f0-9]{64}$/.test(s);
  const species = s => typeof s==='string' && /^[a-z_0-9]{1,64}$/.test(s);
  const petTypes = new Set(['basilisk_pet','catowl_pet','crip_catowl_pet','imp_pet']);
  const roster = rows => {
    if(!Array.isArray(rows)||rows.length>4096) return null;
    const pets=new Map();
    for(const row of rows) {
      if(!Array.isArray(row)||row.length!==2||!serial(row[0])||row[0]>=0xffffffff||!petTypes.has(row[1])||pets.has(row[0])) return null;
      pets.set(row[0],row[1]);
    }
    return pets;
  };
  const validEvents = d => Array.isArray(d?.events) && d.events.length<=8 &&
    Number.isSafeInteger(d.day) && d.day>=0 && Number.isSafeInteger(d.history_count) && d.history_count>=0 &&
    d.events.every((e,i,a)=>species(e?.id) && Number.isSafeInteger(e.day) && e.day>=0 && e.day<=d.day &&
      Number.isSafeInteger(e.index)&&e.index>=0 && e.index<(i?a[i-1].index:d.history_count) &&
      Number.isSafeInteger(e.variant)&&e.variant>=0) && Array.isArray(d.chests) &&
    d.chests.every(r=>Array.isArray(r)&&r.length===3&&serial(r[0])&&Number.isSafeInteger(r[1])&&Number.isSafeInteger(r[2]));
  function decode(r,view) {
    const {topic,state,file:last}=view;
    if(r?.ok!==true||r.topic!==topic||!token(r.key)||!token(r.tag)||!serial(r.written)||
        r.written>8640000000000000||!/^slot\d+$/i.test(r.slot)||!/^game\d+\.sav$/i.test(r.file))return null;
    if(topic==='pets' && r.source==='current_save'){
      if(r.pid!==state.pid||r.world_session!==state.world_session||
          !/^slot[1-9]\d{0,2}$/.test(r.slot)||!/^game[1-4]\.sav$/.test(r.file))return null;
    }else if(r.source!=='recent_save'||(topic==='pets' &&
        ('pid' in r||'world_session' in r||last?.source==='current_save')))return null;
    if(r.unchanged===true) {
      if(!last||last.source!==r.source||last.tag!==r.tag||last.key!==r.key||
         last.slot!==r.slot||last.file!==r.file||r.data!=null)return null;
      return {...last,written:r.written};
    }
    if(r.unchanged!==false||!(topic==='pets'?roster(r.data?.pets):validEvents(r.data)))return null;
    return r;
  }
  const overlaps=(a,b)=>[...a].filter(([n,k])=>b.get(n)===k).length;
  const formatSlot=r=>'槽位 '+r.slot.slice(4);
  const formatTime=r=>new Date(r.written).toLocaleString('zh-CN',{month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit',second:'2-digit',hour12:false});
  const line=(a,b)=>'<div class="row-between"><span>'+escape(a)+'</span><small>'+escape(b)+'</small></div>';
  const historyName=e=>{
    const list=(events()||[]).filter(r=>r.id===e.id);
    return (list[0]?.title||e.id)+(list.length>1?'（同名事件）':'');
  };
  // Older hosts only offered a global snapshot. Keep its explicitly unbound
  // preview separate. Never promote it (or the old browser cache) to a save.
  function oldPreview(file,state,live) {
    let extra='';
    try {
      const saved=JSON.parse(localStorage.getItem('ctw:pet-roster:1:'+file.key));
      const old=roster(saved?.pets);
      if(old?.size && serial(saved.pid) && token(saved.world) && serial(saved.written) &&
         saved.written<=file.written && saved.pid!==state.pid)
        extra='游戏进程变化后，旧记录中有 '+overlaps(live,old)+' 只与本局编号和种类相同。';
    } catch (_) {}
    return '旧版记录未核实所属世界，无法确认保存状态。'+extra;
  }
  function explainPets(view,file){
    const live=view.live, disk=roster(file.data.pets);
    if(!live||!disk)return null;
    const bound=file.source==='current_save';
    const same=overlaps(live,disk), added=live.size-same, missing=disk.size-same;
    const changes=[], matches=[];
    for(const [n,k] of live){
      const name=petName(k)+' #'+n;
      if(disk.get(n)===k)matches.push(line(name,bound?'已保存':'两边都有'));
      else changes.push(line(name,'仅本局'));
    }
    for(const [n,k] of disk)if(live.get(n)!==k)changes.push(line(petName(k)+' #'+n,'仅存档'));
    const rows=changes.concat(matches).join('')||'<p class="help">两边都没有宠物记录。</p>';
    if(!bound){
      const summary=changes.length?'名单差异 · '+changes.length+' 项':'名单一致 · '+same+' 只';
      return {label:'未确认 · '+formatSlot(file)+' · '+summary,waiting:true,
        text:oldPreview(file,view.state,live),rows};
    }
    const diff=[added?'仅本局 '+added:'',missing?'仅存档 '+missing:''].filter(Boolean).join(' · ');
    const summary=diff||(same?'已保存 '+same+' 只':'暂无宠物');
    return {label:formatSlot(file)+' · '+summary,waiting:!!diff,disk,rows,
      text:'本局 '+live.size+' 只，上次保存 '+disk.size+' 只。按编号和种类核对，包含未探索区域。'+
        (added?'仅本局的宠物尚未在上次保存中找到。':'')+
        (missing?'仅存档的宠物当前未读到。':'')+
        (view.state.auto_replenish?.enabled===true?'自动补足仅在本局开启。':'')};
  }
  // live-data calls show immediately before rendering cards. Wait for that
  // synchronous render, then locate each card without relying on visual order.
  function paintCards(view){
    queueMicrotask(()=>{
      if(panels.get('pets')!==view || (view && !view.button.isConnected))return;
      const pets=new Map(view?.state.pets.map(p=>[p.address,p]));
      const disk=view?.info?.disk;
      for(const card of document.querySelectorAll('[data-pet-panel] [data-live-pet]')){
        const pet=pets.get(card.dataset.livePet);
        const region=card.querySelector('.pet-point small');
        let badge=region?.querySelector('[data-pet-save]');
        if(!region||!pet||card.dataset.species!==pet.pet_type||
           !card.querySelector('.tag')?.textContent.endsWith('#'+pet.serial)){
          badge?.remove();
          continue;
        }
        const status=!disk?'unknown':disk.get(pet.serial)===pet.pet_type?'saved':'live-only';
        if(badge?.dataset.petSave===status)continue;
        if(!badge)badge=region.appendChild(document.createElement('span'));
        badge.dataset.petSave=status;
        badge.textContent=' · '+(status==='saved'?'已保存':status==='live-only'?'仅本局':'未确认');
      }
    });
  }
  function explainEvents(view,file){
    const d=file.data, list=d.events;
    const live=view.state.chests;
    if(!Array.isArray(live))return null;
    const pairs=d.chests.filter(([n,x,y])=>live.some(c=>c.serial===n&&c.col===x&&c.row===y));
    const match=pairs.length===live.length && live.length===d.chests.length;
    return {label:list.length?'上次记录 · '+historyName(list[0]):formatSlot(file)+' · 暂无记录',waiting:!match,
      text:'第 '+d.day+' 天，存档中有 '+d.chests.length+' 个盒子。'+
         (!match?'盒子与本局不一致，可能尚未保存或属于其他世界。':pairs.length?'盒子编号与位置一致。':'')+
         '只列出存档已记录的最近事件，同名事件不推测具体变体。',
      rows:list.map(e=>line('第 '+e.day+' 天 · '+historyName(e),e.id+' · 变体 '+e.variant)).join('') ||
        '<p class="help">暂未读取到已开盒的事件。</p>'};
  }
  function petDetail(view){
    const {info,file,error}=view;
    if(!info)return '<p class="help">'+escape(error||'正在核对本世界的存档…')+'</p>';
    return '<b>'+escape(formatSlot(file)+' · '+file.file+' · '+formatTime(file))+'</b>'+
      '<p class="help" style="margin-top:8px">'+escape(info.text)+'</p>'+
      '<div class="play-record-detail">'+info.rows+'</div>';
  }
  function paint(view) {
    const b=view.button, pets=view.topic==='pets';
    if(!b.isConnected || panels.get(view.topic)!==view)return;
    const file=view.file;
    const info=file && (pets?explainPets(view,file):explainEvents(view,file));
    const title=info?.label || (pets?(view.error?'保存状态未确认':'正在核对存档…'):view.error?'存档待更新':'');
    if(b.textContent!==title)b.textContent=title;
    b.title=info?formatTime(file)+' · '+file.file+(pets?' · 查看宠物对照':' · 点击查看最近存档对照'):view.error||'';
    b.dataset.note=info&&!info.waiting?'matched':'pending';
    b.hidden=!title;
    view.info=info;
    if(pets){
      paintCards(view);
      if(view.detail?.isConnected){
        const html=petDetail(view);
        if(view.html!==html){
          view.detail.innerHTML=html;
          view.html=html;
        }
      }
    }
  }
  async function fetch(view) {
    if(view.inflight)return;
    view.inflight=true;
    view.readAt=Date.now();
    const args={topic:view.topic,known:view.file?.tag||null};
    if(view.topic==='pets'){
      args.expected_pid=view.state.pid;
      args.expected_world_session=view.state.world_session;
    }
    try {
      const r=await invoke('get_recent_play_record',args);
      if(!view.button.isConnected || panels.get(view.topic)!==view)return;
      const next=decode(r,view);
      view.file=next;
      view.error=next?'':r?.error||(view.topic==='pets'?'无法核对本世界的存档，请稍后刷新':'存档记录不完整，请稍后刷新');
    } catch(_) {
      view.file=null;
      view.error='当前无法读取存档，请稍后刷新';
    } finally {
      view.inflight=false;
      paint(view);
    }
  }
  function discard(topic){
    const view=panels.get(topic);
    if(!view)return;
    view.detail?.closest('.dialog-overlay')?.remove();
    view.button.hidden=true;
    view.button.textContent='';
    view.button.title='';
    delete view.button.dataset.note;
    panels.delete(topic);
    if(topic==='pets')paintCards();
  }
  function show(topic,state) {
    const button=document.querySelector('[data-play-record="'+topic+'"]');
    if(!button)return;
    const pets=topic==='pets';
    const live=pets && Array.isArray(state?.pets) && state.pet_count===state.pets.length &&
      state.pets.every(p=>p?.identity_state==='verified') && roster(state.pets.map(p=>[p.serial,p.pet_type]));
    if(!state?.ok||!serial(state.pid)||!token(state.world_session)||(pets&&(!live||state.pending_error))) {
      discard(topic);button.hidden=true;return;
    }
    let view=panels.get(topic);
    if(!view||view.button!==button||view.state.world_session!==state.world_session||view.state.pid!==state.pid){
      discard(topic);
      view={topic,button,state,readAt:0};
      panels.set(topic,view);
    }else if(pets&&(live.size!==view.live.size||overlaps(live,view.live)!==live.size)){
      // Discard any pending reply for the previous list, including same-count
      // replenishment. A still-open dialog follows only the same world.
      view={topic,button,state,readAt:0,detail:view.detail};
      panels.set(topic,view);
    }
    view.state=state;
    view.live=live;
    paint(view);
    if((pets&&!view.readAt)||(!document.hidden&&Date.now()-view.readAt>=8000))void fetch(view);
  }
  window.addEventListener('click',e=>{
    const button=e.target.closest('[data-play-record]');
    if(!button)return;
    e.preventDefault();e.stopImmediatePropagation();
    const view=panels.get(button.dataset.playRecord);
    if(!view||button!==view.button)return;
    if(view.topic==='pets'){
      view.html=petDetail(view);
      dialog('宠物存档对照','<div data-pet-save-detail>'+view.html+'</div>');
      view.detail=document.querySelector('[data-pet-save-detail]');
      void fetch(view);
      return;
    }
    const {info,file}=view;
    if(!info){
      dialog('最近存档','<p class="help">'+escape(view.error||'正在读取存档')+'</p>');
      void fetch(view);
      return;
    }
    dialog('潘多拉开盒记录',
      '<b>'+escape(formatSlot(file)+' · '+file.file+' · '+formatTime(file))+'</b>'+
      '<p class="help" style="margin-top:8px">'+escape(info.text)+'</p>'+
      '<div class="play-record-detail">'+info.rows+'</div>'+
      '<p class="help">仅对照最近一次自动保存的文件，可能和当前世界不同。</p>');
  },true);
  return {show,reset:()=>{for(const topic of panels.keys())discard(topic);}};
};
