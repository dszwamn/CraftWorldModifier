// One reviewed document per editor, kept in this session only. No XML or
// filesystem paths from the webview are accepted as export destinations.
(() => {
  'use strict';
  const kinds=new Map([['ctw-recipe-copy/1','配方'],['ctw-shop-copy/1','商店'],['ctw-magic-copy/1','法术'],['ctw-pandora-copy/1','潘多拉'],['ctw-rate-copy/1','倍率'],['ctw-wave-copy/1','红门波次']]);
  const kind=d=>d?.project?.format;
  const hash=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
  const label=d=>kinds.get(kind(d));
  const path=v=>typeof v==='string'?v.replaceAll('\\','/'):'';
  const revisionMatch=(docs,expected)=>docs.length===expected.length&&expected.every(old=>
    docs.some(d=>kind(d)===kind(old)&&d.revision===old.revision));
  const fields=p=>p.changed_cells??p.fields??p.changes.length;
  function valid(r){
    if(r?.ok!==true||r.read_only!==true||!hash(r.revision)||!Number.isSafeInteger(r.bytes)||r.bytes<1||
       !Array.isArray(r.documents)||!r.documents.length||r.documents.length>kinds.size)return false;
    const files=new Map(),formats=new Set(),shared=new Set();
    for(const d of r.documents){
      const p=d?.project;
      if(!label(d)||formats.has(kind(d))||!hash(d.revision)||!Array.isArray(p.files)||!p.files.length||
        !Array.isArray(p.changes)||!p.changes.length||!Number.isSafeInteger(fields(p))||fields(p)<1)return false;
      formats.add(kind(d));
      for(const f of p.files){
        const name=path(f.file).toLowerCase();
        if(!name||!hash(f.original)||!hash(f.copy)||f.original===f.copy)return false;
        const other=files.get(name);
        if(other){
          const merged=r.merged?.[f.file];
          if(kind(d)!=='ctw-rate-copy/1'||!['ctw-shop-copy/1','ctw-magic-copy/1'].includes(other.type)||
            shared.has(name)||other.file!==f.file||other.original!==f.original||!hash(merged)||
            [f.copy,f.original,other.copy].includes(merged))return false;
          shared.add(name);
        }else files.set(name,{...f,type:kind(d)});
      }
      if(!p.changes.every(c=>p.files.some(f=>f.file===c.file&&f.original===c.file_revision)))return false;
    }
    return r.files===files.size&&shared.size===Object.keys(r.merged||{}).length;
  }

  const panel=`<section id="xml-bundle">
    <div class="xb-line"><strong id="xb-total"></strong>
      <button class="btn" id="xb-undo">撤销</button><button class="btn" id="xb-redo">重做</button>
      <button class="btn" id="xb-import" title="可多选配方、商店、法术、潘多拉、倍率和红门波次的独立 JSON 清单">导入清单…</button>
      <input id="xb-upload" type="file" accept=".json,application/json" hidden multiple>
      <button class="btn" id="xb-open" title="按留存原件复核整合目录，游戏更新或移走后仍可恢复">打开目录…</button>
    </div>
    <div id="xb-list"></div>
    <div id="xb-status" role="status"></div>
    <div class="xb-line xb-footer">
      <button class="btn" id="xb-clear">清空暂存</button>
      <button class="btn" id="xb-recover" title="重新选择已核对的目录，另存原件到独立目录">另存恢复副本…</button>
      <button class="btn soft" id="xb-review">核对差异</button>
      <button class="btn primary" id="xb-export">导出整合副本</button>
    </div>
  </section>`;
  window.CTWXmlBundle=({dialog,escape,invoke,source,editRates,editWaves})=>{
    let drafts=[],past=[],future=[],version=0,archive=null;
    const retained=()=>archive&&revisionMatch(archive.documents,drafts)?archive:null;
    const ordered=docs=>[...kinds.keys()].flatMap(k=>docs.filter(d=>kind(d)===k));
    function refresh(){
      const button=document.querySelector('[data-xml-bundle]');
      if(button)button.textContent='整合 XML'+(drafts.length?' · '+drafts.length:'…');
    }
    function replace(docs,remember=true){
      if(remember){past=[...past.slice(-7),drafts];future=[];}
      drafts=ordered(docs);version++;refresh();
    }
    // Bind a single compact action in each editor. Staging a new revision
    // replaces just its own category, with an undo entry in the shared list.
    function link(button,read,notify){
      const prior=d=>drafts.find(old=>kind(old)===kind(d));
      function update(disabled){
        const d=read(),old=prior(d);
        button.disabled=disabled||!d;
        button.textContent=!old?'暂存到整合':old.revision===d.revision?'查看整合':'更新暂存';
      }
      button.onclick=()=>{
        const d=read();
        if(button.disabled||!d||!label(d))return;
        if(prior(d)?.revision===d.revision)return open();
        replace([...drafts.filter(old=>kind(old)!==kind(d)),structuredClone(d)]);
        update(false);
        notify('已暂存'+label(d)+' · 共 '+drafts.length+' 类。点击“查看整合”或在“本地与内嵌数据”中打开。');
      };
      return update;
    }
    function line(c){
      const changes=[];
      const add=(name,a,b)=>{if(a!==b)changes.push(`<span>${escape(name)}　${escape(a??'未填写')} → <b>${escape(b??'未填写')}</b></span>`);};
      if(Array.isArray(c.after))c.after.forEach((v,i)=>add('第 '+(i+1)+' 格',c.before[i]||'空',v||'空'));
      else if(c.field)add(window.CTWRateCopy?.labels?.[c.field]||window.CTWWaveCopy?.labels?.[c.field]||c.field,c.before,c.after);
      else{add('标价',c.before.price,c.after.price);add('每包',c.before.pack,c.after.pack);}
      return `<div class="xb-diff"><div><b>${escape(c.id??c.item)}</b> · 第 ${escape(c.index+1)} 条<small>${escape(c.file)}</small></div>
        <div>${changes.join('')}</div></div>`;
    }
    function open(){
      dialog('整合 XML 副本',panel);
      const host=document.getElementById('xml-bundle'),el=k=>host.querySelector('#xb-'+k);
      let busy=false,checked=null;
      const mark=(s,warn=false)=>{el('status').textContent=s;el('status').classList.toggle('gold',warn);};
      const hint='导出后，原件在 original，改动在 modified，单类清单在 plans。';
      const compared=new Map([['matching','本机对应文件与留存原件一致。'],
        ['different','本机文件已变化。仅恢复留存版本到独立目录。'],
        ['unavailable','无法读取全部本机来源。仍可另存留存版本。']]);
      function controls(){
        for(const key of ['import','open','clear','review','export','recover','undo','redo'])el(key).disabled=busy;
        el('undo').disabled||=!past.length;el('redo').disabled||=!future.length;
        el('clear').disabled||=!drafts.length;el('review').disabled||=!drafts.length;
        el('export').disabled||=!checked;el('recover').disabled||=!retained();
        el('review').textContent=retained()?'与本机核对':'核对差异';
        el('list').inert=busy;
      }
      function render(){
        const total=new Set(drafts.flatMap(d=>d.project.files.map(f=>path(f.file).toLowerCase()))).size;
        el('total').textContent=drafts.length+' 类 · '+total+' 份 XML';
        el('list').innerHTML=drafts.map((d,i)=>{
          const p=d.project;
          return `<article><div class="xb-line">
            <strong>${label(d)}</strong><span>${p.files.length} 份 XML · ${fields(p)} 处变更</span>
            ${(kind(d)==='ctw-rate-copy/1'&&editRates||kind(d)==='ctw-wave-copy/1'&&editWaves)?'<button class="btn soft" data-xb-resume="'+i+'">继续编辑</button>':''}
            <button class="btn" data-xb-remove="${i}" aria-label="移除${label(d)}">移除</button></div>
            <details><summary>查看来源和差异</summary><div data-xb-detail="${i}"></div></details></article>`;
        }).join('')||'<div class="empty-state">核对配方、商店、法术、倍率、波次副本或演练潘多拉事件后，点“暂存到整合”。<br>也可以多选导入单类清单，或打开已有整合目录。</div>';
        controls();
      }
      el('list').onclick=e=>{
        if(busy)return;
        const resume=e.target.closest('[data-xb-resume]');
        if(resume){
          const d=drafts[Number(resume.dataset.xbResume)];
          if(kind(d)==='ctw-rate-copy/1')editRates(structuredClone(d));
          if(kind(d)==='ctw-wave-copy/1')editWaves(structuredClone(d));
          return;
        }
        const remove=e.target.closest('[data-xb-remove]');
        if(remove){change(drafts.filter((_,i)=>i!==Number(remove.dataset.xbRemove)));return;}
        const more=e.target.closest('[data-xb-more]');
        const node=e.target.closest('details')?.querySelector('[data-xb-detail]');
        if(!node||!more&&node.childElementCount)return;
        const p=drafts[Number(node.dataset.xbDetail)].project;
        const start=Number(more?.dataset.xbMore||0),end=start+60;
        more?.remove();
        node.insertAdjacentHTML('beforeend',p.changes.slice(start,end).map(line).join('')+
          (end<p.changes.length?`<button class="btn" data-xb-more="${end}">继续查看 · 余 ${p.changes.length-end} 条</button>`:''));
      };
      function change(docs,remember=true){
        if(busy)return;
        replace(docs,remember);checked=null;mark(retained()?'已恢复留存清单 · '+retained().project_path:hint);render();
      }
      el('undo').onclick=()=>{future.push(drafts);change(past.pop(),false);};
      el('redo').onclick=()=>{past.push(drafts);change(future.pop(),false);};
      el('clear').onclick=()=>change([]);
      async function run(action,files){
        if(busy||!host.isConnected||el(action).disabled)return;
        const ticket=version,origin=source(),prior=action==='export'?checked:retained(),stored=drafts;
        const current=()=>host.isConnected&&ticket===version;
        const sameSource=()=>{if(source()!==origin)throw Error('本地来源已变化，请重新核对。');};
        const directory=action==='open'||action==='recover',saving=action==='export';
        busy=true;controls();mark(directory?'请选择含 xml-project.json 的整合目录…':saving?'正在留存原件和核对副本…':'正在重读来源和核对差异…');
        try{
          let r;
          const documents=stored.map(d=>JSON.stringify(d));
          if(action==='import'){
            if(files.length>kinds.size||files.some(f=>f.size>2097152))throw Error('每类限一份，每份最多 2 MiB。');
            const raw=await Promise.all(files.map(f=>f.text()));
            if(!current())return;
            sameSource();
            const seen=new Set(stored.map(kind));
            for(const text of raw){
              let d;
              try{d=JSON.parse(text);}catch{throw Error('清单不是有效的 JSON。');}
              if(!label(d))throw Error('请导入配方、商店、法术、潘多拉、倍率或红门波次单类清单，整合目录请用“打开目录”。');
              if(seen.has(kind(d)))throw Error(label(d)+'清单重复，请先移除旧暂存或在对应编辑器中更新。');
              seen.add(kind(d));
            }
            documents.push(...raw);
          }
          if(directory)r=await invoke('open_xml_bundle',{revision:action==='recover'?prior.revision:null,recover:action==='recover'});
          else if(saving)r=await invoke('export_xml_bundle',{documents,revision:prior.revision});
          else r=await invoke('preview_xml_bundle',{documents});
          if(!current())return;
          sameSource();
          if(directory&&r?.cancelled===true&&r.ok===false){mark('已取消，清单保持不变。');return;}
          if(!r?.ok)throw Error(r?.error||'整合清单核对失败');
          if(!valid(r))throw Error('返回的文件和变更数量不一致。');
          const expected=action==='import'?documents.map(s=>JSON.parse(s)):stored;
          if(action!=='open'&&!revisionMatch(r.documents,expected))throw Error('清单与本次选择不符。');
          if((action==='recover'||saving||action==='review'&&prior)&&(prior.revision!==r.revision||prior.bytes!==r.bytes||prior.files!==r.files))
            throw Error('核对结果已过期，请重新核对。');
          if((directory||saving)&&(!path(r.folder)||path(r.project_path)!==path(r.folder)+'/xml-project.json'||r.verified_originals!==true))
            throw Error('整合目录与原件未通过核对。');
          if(directory&&!compared.has(r.source_state))throw Error('缺少本机来源对照结果。');
          if(action==='recover'&&(!path(r.recovery_path)||path(r.recovery_path)===path(r.folder)))throw Error('未生成独立恢复目录。');
          if(action==='open'||action==='import')replace(r.documents);
          if(directory||saving)archive=r;
          checked=directory||saving?null:r;
          const paired=Object.keys(r.merged||{}).length;
          const shared=paired?'其中 '+paired+' 份已合并不同字段。':'';
          const status=(directory?compared.get(r.source_state):'')+shared;
          mark(action==='recover'?'已另存 '+r.files+' 份原件。'+status+r.recovery_path:
            directory||saving?'留存原件和副本均一致。'+status+(r.plans?.length?'单类清单在 plans。':'')+r.project_path:
            action==='review'&&prior?'与本机核对一致。可另存原件或导出新副本。'+shared+prior.project_path:
            '已核对 '+r.documents.length+' 类 · '+r.files+' 份 XML · 共 '+r.bytes.toLocaleString('zh-CN')+' 字节。'+shared+hint,
            directory&&r.source_state!=='matching');
          render();
        }catch(e){if(current()){
          checked=null;
          mark(String(e?.message||e)+(action==='review'&&retained()?'。本机核对未通过，仍可另存已核对的留存原件。':''),true);
        }}
        finally{busy=false;if(host.isConnected)controls();}
      }
      el('import').onclick=()=>el('upload').click();
      el('upload').onchange=()=>{
        const files=[...el('upload').files];el('upload').value='';
        if(files.length)run('import',files);
      };
      for(const k of ['review','export','open','recover'])el(k).onclick=()=>run(k);
      mark(retained()?'可另存已核对的原件 · '+retained().project_path:hint);render();
    }
    return {open,link,refresh};
  };
})();
