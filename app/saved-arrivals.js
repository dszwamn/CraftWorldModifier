// A difference across two files is not a stable worker identity. Only a
// manual selection in the exact reviewed file can open the skill editor.
(() => {
  'use strict';
  const hash=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
  const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  const count=n=>Number.isSafeInteger(n)&&n>=0&&n<=100000;
  function verify(r,world,wanted,prior=null,fields=null){
    const invalid=()=>{throw Error('名单、方案或存档与本次核对不一致，请重新读取。');};
    if(!r?.ok)throw Error(r?.error||'无法对照存档名单。');
    const {source:s,candidate:c,rows}=r;
    if(r.read_only!==true||r.applied!==false||r.live!==false||r.same_world_confirmed!==false||
       !s||!['profile','slot','file'].every(k=>s[k]===world[k])||!hash(s.sha256)||!hash(r.backup_sha256)||!hash(r.stamp)||
       !c||!['index','name','gender'].every(k=>c[k]===wanted[k])||
       !Array.isArray(c.skills)||c.skills.length!==wanted.skills.length||
       c.skills.some((v,i)=>v.id!==wanted.skills[i].id||v.value!==wanted.skills[i].value)||
       ![r.before,r.after,r.common,r.left,r.conflicts].every(count)||!Array.isArray(rows)||
       r.before!==r.common+r.left+r.conflicts||r.after!==r.common+rows.length+r.conflicts)invalid();
    const serials=new Set(),keys=new Set();
    for(const p of rows){
      if(!Number.isInteger(p.serial)||p.serial<1||p.serial>=4294967295||serials.has(p.serial)||
         !hash(p.name_key)||keys.has(p.name_key)||typeof p.name!=='string'||!p.name||
         !['男','女'].includes(p.gender)||!count(p.index)||p.index>=4096||typeof p.custom!=='boolean'||
         p.exact!==(!p.custom&&p.name===c.name&&p.gender===c.gender&&p.index===c.index)||
         !count(p.same_name)||!p.same_name||p.same_name>r.after||!Array.isArray(p.skills)||p.skills.length!==c.skills.length||
         !Array.isArray(p.arrival_days)||p.arrival_days.length>65536||
         p.arrival_days.some((d,i,a)=>!Number.isSafeInteger(d)||d<1||(i>0&&d<a[i-1])))invalid();
      serials.add(p.serial);keys.add(p.name_key);
      for(const [i,v] of p.skills.entries()){
        if(v.id!==c.skills[i].id||v.target!==c.skills[i].value||
           (v.actual!==null&&!Number.isFinite(v.actual))||
           v.changed!==(v.actual!==Math.fround(v.target)))invalid();
      }
    }
    if(!prior){if(r.selection!==null)invalid();return;}
    const {person,report}=prior,d=r.selection;
    if(!d||!['stamp','backup_sha256','before','after','common','left','conflicts'].every(k=>r[k]===report[k])||
       s.sha256!==report.source.sha256||!same(rows,report.rows)||d.serial!==person.serial||!same(d.fields,fields)||
       typeof d.document!=='string'||d.document.length>65536)invalid();
    const doc=JSON.parse(d.document);
    if(doc?.format!=='ctw-resident-plan/1'||!hash(doc.sha256)||!same(doc.changes?.equipment,[])||
       !same(doc.changes.skills,fields.map(i=>[person.skills[i].id,person.skills[i].target])))invalid();
    return d.document;
  }

  window.CTWSavedArrivals=({invoke,escape,dialog,slotLabel,isCurrent,catalog,name,skills,back})=>{
    const wanted={name:catalog.names[name.gender][name.index].name,gender:name.gender==='male'?'男':'女',index:name.index,skills};
    const title=id=>catalog.skills.find(s=>s.id===id)?.name||id;
    const call=(world,selection=null)=>invoke('review_saved_arrival',{world,name,skills,selection});
    const plan=wanted.name+' · '+wanted.gender+' #'+wanted.index+'　'+
      (skills.map(s=>title(s.id)+' '+s.value).join('、')||'未指定技能');
    async function open(prefer=null){
      if(!isCurrent())return;
      dialog('新增居民 · 存档对照',`<section id="arrival-files">
        <div class="an-line"><strong id="an-plan">${escape(plan)}</strong><button id="an-back" class="btn">返回方案</button></div>
        <div class="an-line"><select id="an-world" aria-label="选择存档世界" disabled><option value="">选择槽位与世界</option></select>
          <button class="btn" id="an-read" disabled>核对所选</button>
          <button class="btn soft" id="an-find" disabled>查找全部新增</button><button class="btn" id="an-stop" hidden>停止</button></div>
        <div class="an-content">
          <div id="an-list" aria-label="与备份对照的居民名单"></div>
          <div id="an-detail"><p class="help">手选仅当前存档有的居民，可核对姓名、性别和技能。</p></div>
        </div>
        <div class="an-line"><span id="an-status" role="status">正在读取槽位目录…</span>
          <button class="btn primary" id="an-use" disabled>带入个人方案</button></div>
        <p class="help">同名备份未必更早。仅比较已保存的居民记录。只带入勾选的技能，姓名、性别、装备及其余居民保持原样。</p>
      </section>`);
      const host=document.getElementById('arrival-files'),el=k=>host.querySelector('#an-'+k);
      const current=()=>host.isConnected&&isCurrent();
      const status=(msg,warn=false)=>{el('status').textContent=msg;el('status').classList.toggle('gold',warn);};
      const list=el('list'),detail=el('detail'),worlds=[],choices=[];
      let busy=true,stop=false,selected=null;
      const picked=()=>[...detail.querySelectorAll('[data-an-skill]:checked')].map(n=>Number(n.dataset.anSkill));
      function controls(){
        el('world').disabled=el('find').disabled=busy||!worlds.length;
        el('read').disabled=busy||!el('world').value;
        el('use').disabled=busy||!selected||!picked().length;
        for(const b of list.querySelectorAll('[data-an-pick]'))b.disabled=busy;
        for(const b of detail.querySelectorAll('[data-an-skill]'))b.disabled=busy||!selected?.person.skills[Number(b.dataset.anSkill)]?.changed;
      }
      function clear(){
        selected=null;list.replaceChildren();choices.length=0;
        detail.innerHTML='<p class="help">先核对存档，再手动选择一条记录。</p>';
      }
      function append(i,r,error){
        const {world,label}=worlds[i];
        const div=document.createElement('div');
        div.title=world.profile;
        if(!r){
          div.textContent=label+' · '+error;
          div.className='gold';list.append(div);return;
        }
        div.innerHTML=`<b>${escape(label)}</b><small>${r.before} → ${r.after} 人 · 仅当前 ${r.rows.length} · 仅备份 ${r.left} · 同号资料不同 ${r.conflicts}</small>`;
        for(const person of r.rows){
          const b=document.createElement('button');
          b.dataset.anPick=String(choices.length);b.disabled=true;
          b.setAttribute('aria-pressed','false');
          choices.push({person,report:r,world,index:i});
          b.innerHTML=`<span>${escape(person.name)} · ${person.gender} #${person.serial}</span><small>${person.exact?'姓名编号与性别相符':person.custom?'自定义姓名':'姓名编号或性别不同'}</small>`;
          div.append(b);
        }
        if(r.rows.length)list.insertBefore(div,list.querySelector('[data-an-empty]'));
        else{div.dataset.anEmpty='';list.append(div);}
      }
      list.onclick=e=>{
        const b=e.target.closest('[data-an-pick]');
        if(!b||busy||!current())return;
        selected=choices[Number(b.dataset.anPick)];
        const {person:p,report:r,index}=selected;
        for(const node of list.querySelectorAll('[data-an-pick]'))node.setAttribute('aria-pressed',String(b===node));
        el('world').value=String(index);
        detail.innerHTML=`<strong>${escape(p.name)} · ${p.gender} · #${p.serial}</strong>
          <p class="help">${p.custom?'自定义姓名':'姓名编号 #'+p.index} · 本档同名 ${p.same_name} 人<br>
          ${p.exact?'姓名编号与性别符合方案，仍需核对身份。':'姓名或性别与方案不同，带入时保留实际资料。'}</p>
          ${p.skills.map((s,k)=>`<label><input type="checkbox" data-an-skill="${k}" ${s.changed?'':'disabled'}>
            <span>${escape(title(s.id))}</span><span>${s.actual===null?'未持有':Number(s.actual.toFixed(5))} → ${s.target}</span>
            <small>${s.changed?(s.actual===null?'新增':'调整'):'相同'}</small></label>`).join('')||'<p class="help">返回方案指定技能后可带入。</p>'}`;
        detail.scrollTop=0;
        if(p.arrival_days.length){
          const days=p.arrival_days,info=document.createElement('p');
          info.className='help';
          info.textContent='日志中同姓名编号和性别的到达记录共 '+days.length+' 条，最近在第 '+days.at(-1)+' 天。仅供核对，身份待确认。';
          detail.querySelector('p').after(info);
        }
        status('当前 '+r.source.sha256.slice(0,10)+' · 备份 '+r.backup_sha256.slice(0,10));
        controls();
      };
      detail.onchange=controls;
      el('back').onclick=()=>{if(current())back();};
      async function read(all){
        if(busy||!current()||!all&&!el('world').value)return;
        const ids=all?worlds.map((_,i)=>i):[Number(el('world').value)];
        busy=true;stop=false;clear();controls();
        el('stop').hidden=!all;el('stop').disabled=false;
        const seen=new Set();let total=0,failed=0,unique=0;
        for(const i of ids){
          if(!current()||stop)break;
          const {world,label}=worlds[i];
          status('正在核对 '+label+' · '+(total+failed+1)+' / '+ids.length);
          try{
            const report=await call(world);
            if(!current())return;
            verify(report,world,wanted);
            const pair=report.source.sha256+':'+report.backup_sha256;
            if(!seen.has(pair))unique+=report.rows.length;
            seen.add(pair);
            append(i,report);total++;
          }catch(e){
            if(!current())return;
            append(i,null,String(e?.message||e));failed++;
          }
        }
        if(!current())return;
        list.scrollTop=0;busy=false;el('stop').hidden=true;controls();
        status((stop?'已停止 · ':'')+'核对 '+total+' 对 · 仅当前 '+choices.length+' 条 · 按文件对去重后 '+unique+' 条'+(failed?' · 未通过 '+failed+' 份':''),!!failed);
      }
      el('read').onclick=()=>read(false);el('find').onclick=()=>read(true);
      el('stop').onclick=()=>{stop=true;el('stop').disabled=true;};
      el('world').onchange=()=>{clear();controls();status('点“核对所选”读取该世界与备份。');};
      el('use').onclick=async()=>{
        if(!current()||!selected||busy||el('use').disabled)return;
        const {person,world,report}=selected,fields=picked();
        const selection={serial:person.serial,fields,stamp:report.stamp};
        busy=true;controls();status('正在复核两份存档和所选技能…');
        try{
          const r=await call(world,selection);
          if(!current())return;
          const draft=verify(r,world,wanted,selected,fields);
          window.CTWResidentPlan({name_key:person.name_key,pid:null,name:person.name+' · #'+person.serial,
            invoke,escape,dialog,isCurrent,disk:{source:report.source,serial:person.serial,draft,back:()=>open(world)}});
        }catch(e){if(current()){
          clear();status(String(e?.message||e),true);
        }}finally{busy=false;if(current())controls();}
      };
      try{
        const data=await invoke('get_save_manager_catalog');
        if(!current())return;
        if(!data?.ok||!Array.isArray(data.slots))throw Error(data?.error||'无法读取槽位目录。');
        for(const s of data.slots){
          if(!s.profile||!s.slot)continue;
          for(const f of window.CTWSaveWorlds(s)){
            if(!Number.isSafeInteger(f.size)||f.size<8||!Number.isSafeInteger(f.modified_ms))continue;
            const world={profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms};
            const label=slotLabel(s)+' · '+f.name;
            const o=new Option(label,String(worlds.length));
            o.title=s.profile;
            el('world').add(o);worlds.push({world,label});
            if(prefer&&['profile','slot','file'].every(k=>world[k]===prefer[k]))el('world').value=o.value;
          }
        }
        status(worlds.length?'有 '+worlds.length+' 份世界文件。选择一份核对或查找全部新增。':'没有可核对的世界文件。');
      }catch(e){if(current())status(String(e?.message||e),true);}
      finally{busy=false;if(current())controls();}
    }
    open();
  };
})();
