// Read every selected world, including same-name saves under other profiles.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s)),el=id=>q('#ql-'+id);
  const result={ok:false,checks:0,worlds:0,fields:0,unset:0,rows:0,listed:0,tech:0,backups:0,second:0,linked:0,unresolved:0,kills:0,tunnels:0,definitions:0,relocated:0,absent:0,aligned:0,shared:0};
  const check=(v,m)=>{if(!v)throw Error(m);result.checks++;};
  const wait=async(fn,m)=>{
    const t=performance.now();
    while(!fn()){
      if(performance.now()-t>18000)throw Error(m+' '+el('status')?.textContent);
      await new Promise(done=>setTimeout(done,80));
    }
  };
  const set=(n,v,kind='change')=>{n.value=String(v);n.dispatchEvent(new Event(kind,{bubbles:true}));};
  const tab=k=>q('[data-ql-tab="'+k+'"]');
  const fits=()=>q('.dialog').clientHeight+1>=q('.dialog').scrollHeight&&q('.dialog').clientWidth+1>=q('.dialog').scrollWidth;
  async function run(){
    await wait(()=>window.__TAURI__?.core?.invoke && window.CTWLive,'init');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    window.navigate('saves');
    await window.CTWLive.refresh();
    const button=()=>q('[data-quest-log="slot"]');
    await wait(()=>button() && !button().disabled && q('[data-live-slot="0"]'),'saves');
    check(!q('#quest-log'),'explicit only');
    q('[data-live-slot="0"]').click();
    await wait(()=>!button().disabled,'first slot');
    button().click();
    await wait(()=>tab('listed')&&el('load')&&!el('load').disabled&&el('list').textContent,'initial load');
    check(el('slot').value==='1' && el('slot').options.length===catalog.slots.length+1,'active slot');
    for(const [i,row] of catalog.slots.entries()){
      if(i>0)set(el('slot'),i+1);
      check(el('slot').selectedOptions[0].title===row.profile,'profile');
      const files=row.files.filter(f=>/^game\d+\.sav$/i.test(f.name));
      check(el('world').options.length===files.length,'world list');
      for(const f of files){
        const choice=Array.from(el('world').options).find(o=>o.textContent===f.name);
        set(el('world'),choice.value);
        check(!el('list').textContent && q('.ql-views').hidden,'stale file');
        el('load').click();
        await wait(()=>!el('load').disabled,'journal');
        const label=el('status').textContent;
        check(!q('.ql-views').hidden,'no journal '+label);
        const data=await invoke('get_save_quest_log',{profile:row.profile,slot:row.slot,file:f.name,size:f.size,modified_ms:f.modified_ms});
        check(data.ok && data.read_only && !data.live && el('status').title.includes(data.sha256),'file identity');
        const j=data.journal;
        check(j.listed===all('#ql-list summary').length && !q('#ql-list [open]'),'membership and collapsed state');
        check(j.rows.slice(0,j.listed).every((r,k)=>r.position===k+1 && r.listed),'order');
        check(j.known+j.technology+j.conflicts===j.count,'unrecognized records');
        check(fits(),'journal fit');
        if(j.listed){
          q('#ql-list summary').click();
          check(q('#ql-list details[open]').textContent.includes(j.rows[0].id),'details');
          set(el('find'),j.rows[0].id,'input');
          check(q('#ql-list summary') && !q('#ql-list [open]'),'search');
        }
        tab('other').click();
        check(all('#ql-list summary').length===j.count-j.listed && !el('find').value,'unlisted');
        tab('details').click();
        check(j.evidence.linked+j.evidence.unresolved===j.technology,'all research classified');
        const evidence=all('#ql-list details');
        const byText=key=>evidence.filter(row=>row.textContent.includes(key));
        check(byText('科技表 · ').length===j.evidence.linked,'verified research progress');
        check(byText('研究待核对').length===j.evidence.unresolved,'unresolved research');
        check(byText('研究待核对').every(row=>!row.querySelector('summary').innerText.includes('%')),'no unreliable percentage');
        check(byText('击败目标编号').length===j.evidence.kills,'per-task targets');
        check(byText('隧道坐标').length===j.evidence.tunnels,'coordinates');
        const described=j.rows.filter(r=>r.source==='matched'&&r.definition?.targets?.length);
        check(byText('定义来源 · ').length===described.length,'distinct definition source');
        const relocated=j.rows.filter(r=>Array.isArray(r.research?.named_position));
        const absent=j.rows.filter(r=>r.research?.named_position===null);
        check(byText('同名科技在第').length===relocated.length&&byText('本档科技表中没有同名节点').length===absent.length,'index and name separated');
        const aligned=relocated.filter(row=>row.research.alignment);
        const shared=aligned.filter(row=>row.research.alignment.task_count>1);
        check(byText('文件行号吻合').length===aligned.length&&byText('同名研究任务共').length===shared.length,'definition offsets');
        for(const row of aligned){
          const card=evidence.find(e=>e.textContent.includes(row.id)),a=row.research.alignment;
          check(card&&card.textContent.includes(a.source)&&card.textContent.includes(a.library)&&
            card.textContent.includes('未计入任务进度')&&!card.querySelector('summary').innerText.includes('%'),'no inferred progress');
        }
        result.aligned+=aligned.length;result.shared+=shared.length;
        result.definitions+=described.length;result.relocated+=relocated.length;result.absent+=absent.length;
        for(const r of described.filter(r=>r.requirements.some(c=>c.kind==='kill'))){
          const displayed=evidence.find(e=>e.textContent.includes(r.id));
          check(displayed&&r.definition.targets.every(t=>t.items.every(i=>displayed.textContent.includes(i.id))),'named targets with stored codes');
        }
        if(evidence.length){
          evidence[0].querySelector('summary').click();
          check(fits()&&evidence[0].open,'condition layout');
        }
        for(const k of ['linked','unresolved','kills','tunnels'])result[k]+=j.evidence[k];
        tab('missing').click();
        check(all('#ql-list .ql-missing').length===j.missing.length,'missing definitions');
        tab('compare').click();
        if(data.backup.ok){
          check(all('#ql-list .ql-missing').length===data.backup.changes.length,'backup diff');
          result.backups++;
        }
        check(!el('fields').hidden&&q('#world-fields').hidden,'event opt-in');
        el('fields').click();
        check(data.fields?.ok&&data.fields.count===all('.wf-row').length&&fits(),'disk world fields');
        q('[data-wf-group="unset"]').click();
        check(data.fields.unset===all('.wf-row').length,'disk unassigned count');
        check(q('[data-wf-group="changed"]').disabled!==!!data.backup?.fields?.ok,'backup present');
        result.fields+=data.fields.count;
        result.unset+=data.fields.unset;
        el('fields').click();
        check(q('#world-fields').hidden&&!q('.ql-views').hidden,'restore quest tab');
        result.worlds++;result.rows+=j.count;result.listed+=j.listed;result.tech+=j.technology;
        if(f.name!=='game1.sav')result.second++;
      }
    }
    const row=catalog.slots[0],f=row.files.find(v=>/^game\d+\.sav$/i.test(v.name));
    const stale=await invoke('get_save_quest_log',{profile:row.profile,slot:row.slot,file:f.name,size:f.size+1,modified_ms:f.modified_ms});
    check(!stale.ok && stale.error.includes('变化'),'stale metadata');
    el('reload').click();
    await wait(()=>!el('reload').disabled,'reload');
    check(!el('list').textContent && !window.__CTW_ERRORS?.length,'reload clears');
    result.slots=catalog.slots.length;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,255);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
