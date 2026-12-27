// One screen per explicit request. A result never selects any layer or object.
(() => {
  'use strict';
  const count=(n,max=400000)=>Number.isSafeInteger(n)&&n>=0&&n<=max;
  const text=t=>typeof t==='string'&&t.trim().length>0;
  const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
  const file=f=>f&&count(f.size,64*1024*1024)&&f.size>=8&&count(f.modified_ms,Number.MAX_SAFE_INTEGER)&&hash(f.sha256);
  const side=s=>s&&count(s.registered,512)&&count(s.matches,s.registered)&&count(s.candidates,s.registered-s.matches)&&
    count(s.outside,20000)&&(s.warning===null||text(s.warning));
  const kinds=['added','changed','near','same','none','error'];
  const names=['填入层或新增对象','其他模板变化','仅周边变化','匹配范围未变','无吻合模板','无法对照'];
  function check(out){
    const fail=()=>{throw Error('筛查结果不完整或来源有冲突，请重新筛查。');};
    if(!out?.ok)throw Error(out?.error||'无法筛查结构变化。');
    if(out.read_only!==true||out.can_delete!==false||out.ownership_confirmed!==false||out.live!==false||
       !count(out.total,Number.MAX_SAFE_INTEGER)||!Array.isArray(out.entries)||out.entries.length!==Math.min(128,out.total))fail();
    const seen=new Set(),pairs=new Map();
    const rows=out.entries.map((entry,i)=>{
      const s=entry?.ok?entry.source:entry;
      const id=JSON.stringify([s?.profile,s?.slot,s?.file]);
      if(!text(s?.profile)||!/^slot\d+$/i.test(s.slot)||!/^game\d+\.sav$/i.test(s.file)||seen.has(id))fail();
      seen.add(id);
      if(entry.ok===false&&text(entry.error))return {entry,i,s,kind:'error',rooms:[]};
      const {details:d,backup:b,duplicate}=entry;
      if(entry.ok!==true||!file(s)||!s.modified_ms||!file(b)||!hash(d?.comparison)||!side(d.before)||!side(d.after)||
         !Array.isArray(d.rooms)||d.rooms.length>d.before.matches+d.after.matches)fail();
      const fingerprint=b.sha256+s.sha256;
      if(duplicate!==(pairs.get(fingerprint)??null))fail();
      if(duplicate===null)pairs.set(fingerprint,i);
      else if(JSON.stringify(d)!==JSON.stringify(out.entries[duplicate].details))fail();
      const ids=[new Set(),new Set()];
      for(const r of d.rooms){
        if(!r||!text(r.label)||!count(r.col,999)||!count(r.row,999)||!count(r.total)||!r.total||
           ![r.filled,r.emptied,r.replaced].every(n=>count(n,r.total))||r.filled+r.emptied+r.replaced>r.total||
           ![r.gained,r.lost,r.changed,r.conflicts].every(n=>count(n,20000))||!count(r.distant,200000)||
           typeof r.comparable!=='boolean'||typeof r.near!=='boolean'||(r.before_index===null&&r.after_index===null))fail();
        for(const [j,k] of ['before','after'].entries()){
          const n=r[k+'_index'];
          if(n===null)continue;
          if(!count(n,d[k].registered-1)||ids[j].has(n))fail();
          ids[j].add(n);
        }
        const touched=r.emptied||r.lost||r.changed||r.replaced||r.before_index===null||r.after_index===null;
        if(r.kind!==(r.filled||r.gained?'added':touched?'changed':r.near?'near':'same'))fail();
      }
      if(d.before.matches!==ids[0].size||d.after.matches!==ids[1].size)fail();
      const rooms=[...d.rooms].sort((a,b)=>kinds.indexOf(a.kind)-kinds.indexOf(b.kind));
      return {entry,i,s,rooms,kind:rooms[0]?.kind||'none'};
    });
    if(pairs.size!==out.distinct)fail();
    return rows.sort((a,b)=>kinds.indexOf(a.kind)-kinds.indexOf(b.kind)||Number(a.entry.duplicate!=null)-Number(b.entry.duplicate!=null)||a.i-b.i);
  }

  window.CTWRoomSurvey=({invoke,dialog,escape,active,slotLabel,inspectPair})=>{
    dialog('筛查结构变化',`<section id="room-survey">
      <div class="rs-toolbar"><input id="rs-find" type="search" aria-label="搜索槽位、世界、模板或坐标" placeholder="槽位、文件、模板、坐标">
        <select id="rs-scope" aria-label="变化类型"></select><button id="rs-scan" class="btn soft">重新筛查</button></div>
      <p id="rs-count" class="help" role="status"></p>
      <div id="rs-rows"></div>
      <p class="help">按同名备份 → 当前存档对照。仅核对至少一侧逐层吻合的房间。新增记录无法单独证明自然生成或归属。</p>
    </section>`);
    const host=document.getElementById('room-survey'),el=k=>host.querySelector('#rs-'+k);
    const here=()=>host.isConnected&&active();
    let busy=false,rows=[],summary='';
    const note=(t,warning=false)=>{el('count').textContent=t;el('count').classList.toggle('gold',warning);};
    const lock=v=>{
      busy=v;host.setAttribute('aria-busy',String(v));
      for(const control of host.querySelectorAll('button,input,select'))control.disabled=v;
    };
    const room=r=>{
      const issues=[r.near?'周边另有变化':'',r.conflicts?'同格、多重登记或编号冲突 '+r.conflicts:'',
        r.distant?'远处变化 '+r.distant+' 格':'',!r.comparable?'仅作局部参考':''].filter(Boolean);
      const sign=r.before_index===null?'仅当前吻合':r.after_index===null?'仅备份吻合':'两侧吻合';
      return `<li>${escape(r.label)} (${r.col}, ${r.row}) · ${sign} · ${r.total} 层，填入 ${r.filled}、清空 ${r.emptied}、替换 ${r.replaced}
        · 固定位置新增 ${r.gained}、缺少 ${r.lost}、记录变化 ${r.changed}${issues.length?' · '+issues.join(' · '):''}</li>`;
    };
    function card({i,s,rooms,entry:e,kind}){
      const title=`<strong title="${escape(s.profile)}">${escape(slotLabel(s))} / ${escape(s.file)}<small>第 ${i+1} 组</small></strong>`;
      if(!e.ok)return `<article data-kind="error">${title}<span></span><span class="gold">${escape(e.error)}</span></article>`;
      const {before:a,after:b}=e.details;
      const labels=[names[kinds.indexOf(kind)],'吻合 '+a.matches+' → '+b.matches];
      const changed=rooms.filter(r=>r.kind!=='same');
      if(changed.length)labels.push('涉及 '+changed.length+' 处');
      if(a.outside||b.outside)labels.push('图外 '+a.outside+' → '+b.outside);
      if(e.duplicate!==null)labels.push('与第 '+(e.duplicate+1)+' 组内容相同');
      if(!e.backup.modified_ms||e.backup.modified_ms>=s.modified_ms)labels.push('时间顺序不明');
      if(s.sha256===e.backup.sha256)labels.push('两份文件相同');
      const first=changed[0];
      const preview=first?escape(first.label)+' · 填入 '+first.filled+' 层 · 新增固定位置 '+first.gained:'登记 '+a.registered+' → '+b.registered+' · 候选 '+a.candidates+' → '+b.candidates;
      const warnings=[...new Set([a.warning,b.warning].filter(Boolean))].map(escape).join(' · ');
      return `<article data-kind="${kind}">${title}
        <button class="btn ${kind==='added'?'':'soft'}" data-rs-open="${i}">逐层核对</button>
        <span>${labels.join(' · ')}</span>
        <details><summary>${preview}</summary><span class="help">${escape(s.profile)}${warnings?' · '+warnings:''}</span>
        ${rooms.length?'<ul>'+rooms.map(room).join('')+'</ul>':''}</details></article>`;
    }
    function paint(){
      const q=el('find').value.toLowerCase().replace(/，/g,',').replace(/,\s+/g,',').trim().split(/\s+/);
      const selected=el('scope').value;
      const visible=rows.filter(({s,kind,rooms,entry})=>{
        if(selected==='unique'?entry.duplicate!=null:selected&&kind!==selected)return false;
        const terms=[slotLabel(s),s.slot,s.profile,s.file,...rooms.map(r=>r.label+' '+r.col+','+r.row)].join(' ').toLowerCase();
        return q.every(t=>terms.includes(t));
      });
      el('rows').innerHTML=visible.map(card).join('')||'<p class="help">未找到符合条件的世界。</p>';
      el('rows').scrollTop=0;
      note(summary+' · 当前显示 '+visible.length+' 组');
    }
    async function scan(){
      if(busy||!here())return;
      rows=[];el('rows').replaceChildren();
      lock(true);note('正在核对各槽位的存档和同名备份…');
      try{
        const out=await invoke('scan_save_room_changes',{});
        if(!here())return;
        rows=check(out);
        const unique=rows.filter(r=>r.entry.ok&&r.entry.duplicate===null);
        const n=rows.filter(r=>r.kind==='error').length;
        summary=`${out.total} 个世界 · 去重后 ${unique.length} 对 · 含新增 ${unique.filter(r=>r.kind==='added').length} 对 · 无法对照 ${n} 组`+
          (out.total>rows.length?' · 仅筛查前 '+rows.length+' 个':'');
        const prior=el('scope').value;
        el('scope').replaceChildren(new Option('全部世界 · '+rows.length,''),new Option('隐藏重复来源','unique'));
        kinds.forEach((k,i)=>el('scope').add(new Option(names[i]+' · '+rows.filter(r=>r.kind===k).length,k)));
        el('scope').value=prior;paint();
      }catch(e){if(here())note(e?.message||String(e),true);}
      finally{if(here())lock(false);}
    }
    el('scan').onclick=scan;
    el('scope').onchange=el('find').oninput=()=>{if(!busy&&summary)paint();};
    el('rows').onclick=async e=>{
      const b=e.target.closest('button[data-rs-open]');
      if(!b||busy||!here())return;
      const row=rows.find(r=>r.i===Number(b.dataset.rsOpen));
      if(!row?.entry.ok)return;
      lock(true);note('正在复读所选世界并核对文件摘要…');
      try{await inspectPair(row.entry,here);}
      catch(error){if(here())note(error?.message||String(error),true);}
      finally{if(here())lock(false);}
    };
    scan();
  };
})();
