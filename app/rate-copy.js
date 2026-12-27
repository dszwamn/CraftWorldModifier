// Stage explicit file/occurrence/field selections in the shared XML workspace.
(() => {
  'use strict';
  const labels={
    capacity:'基础容量',walk:'移动速度',climb:'普通攀爬',ladder:'梯子攀爬',
    idle_hunger:'空闲饥饿间隔',work_hunger:'工作饥饿间隔',respawn:'阵亡后补员等待',
    build:'建造耗时',dig:'挖掘耗时',craft:'制作耗时系数',weapon:'物品攻击系数',
    unarmed:'徒手攻击',explosion_radius:'爆炸法术半径',explosion_attack:'爆炸法术攻击力',
  };
  const groups=[
    ['移动速度',['walk'],'按两种矮人各自的基础速度计算。'],
    ['搬运容量',['capacity'],'仅改勾选类型的基础容量，范围 1 至 256。已有居民的背包和随身物品保持原状。'],
    ['攀爬速度',['climb','ladder'],'普通攀爬与梯子分开选择。'],
    ['饥饿速度',['idle_hunger','work_hunger'],'间隔除以倍率。空闲和工作分别计算，倍率越小，间隔越长。'],
    ['补员速度',['respawn'],'仅改阵亡后的补员等待，间隔除以倍率。保留原有补员频率。'],
    ['建造耗时',['build'],'耗时乘以倍率，越小越快。仅列 1 至 998 的原值，保留零值和特殊大值。'],
    ['挖掘耗时',['dig'],'耗时乘以倍率，越小越快。仅列 1 至 998 的原值，保留零值和特殊大值。'],
    ['制作速度',['craft'],'仅列明确写有 craft_time=x 的物品。原耗时系数除以倍率。'],
    ['攻击力',['unarmed','weapon','explosion_attack'],'徒手、物品攻击系数和爆炸法术分别计算。实际伤害还受装备等因素影响。'],
    ['爆炸范围',['explosion_radius'],'仅列爆炸法术的明确半径。与法术副本同时设置同一项时会提示冲突。'],
  ];
  // The main rates page uses this mapping for direct XML editing.
  const fieldsForTrial={
    carry_capacity_multiplier:'capacity',run_speed_multiplier:'walk',climb_speed_multiplier:'climb',
    hunger_rate_multiplier:'idle_hunger',worker_spawn_multiplier:'respawn',build_time_multiplier:'build',
    dig_time_multiplier:'dig',craft_speed_multiplier:'craft',damage_multiplier:'unarmed',explosion_radius_multiplier:'explosion_radius',
  };
  const pageSize=35, key=r=>JSON.stringify([r.file,r.index,r.field]);
  const hash=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
  const natural=v=>Number.isSafeInteger(v)&&v>=0;
  const friendly=r=>({worker:'男矮人',worker_female:'女矮人',SatietyDecrement:'空闲',SatietyDecrementRun:'工作',
    RespawnWorkerTimeInterval:'补员等待',mexplosion:'爆炸法术'})[r.id]||r.name||r.id;
  const format='ctw-rate-copy/1';
  const capacity=v=>/^\d+$/.test(v)&&+v>0&&+v<=256;
  const amount=v=>typeof v==='string'&&/^\d{1,10}(?:\.\d{1,6})?$/.test(v)&&Number(v)>=.01&&Number(v)<=1000;
  function expectedValue(c){
    const unit=1000000n;
    const read=v=>{
      const [whole,frac='']=v.replace(/^x/,'').split('.');
      return BigInt(whole)*unit+BigInt(frac.padEnd(6,'0'));
    };
    const value=read(c.value),before=read(c.before);
    const step=['unarmed','craft','weapon'].includes(c.field)?1n:unit;
    const inverse=['idle_hunger','work_hunger','respawn','craft'].includes(c.field);
    const [a,b]=c.fixed?[value,1n]:inverse?[before*unit,value]:[before*value,unit];
    const d=b*step,n=(a+d/2n)/d*step;
    if(n===before)return null;
    const decimal=String(n%unit).padStart(6,'0').replace(/0+$/,'');
    return (c.before.startsWith('x')?'x':'')+String(n/unit)+(decimal?'.'+decimal:'');
  }
  function catalog(r){
    const fail=()=>{throw Error('倍率目录与来源数量不一致，请重新打开。');};
    if(!r?.ok||!r.read_only||r.applied!==false||!natural(r.limit)||!r.limit||!Array.isArray(r.warnings)||
       !Array.isArray(r.rows)||!r.total||r.total!==r.rows.length||r.total>60000)fail();
    const points=new Map(),files=new Map();
    for(const p of r.rows){
      if(!p||!Object.hasOwn(labels,p.field)||typeof p.file!=='string'||!p.file||!hash(p.file_revision)||
          files.has(p.file)&&files.get(p.file)!==p.file_revision||!natural(p.index)||typeof p.id!=='string'||!p.id||
          typeof p.name!=='string'||typeof p.before!=='string'||!/^x?\d+(\.\d+)?$/.test(p.before)||points.has(key(p)))fail();
      files.set(p.file,p.file_revision);points.set(key(p),p);
    }
    if(files.size!==r.files)fail();
    return {points,files};
  }
  function checkDocument(document,unchanged,draft){
    const p=document?.project;
    if(!hash(document?.revision)||
       p?.format!==format||!Array.isArray(p.files)||!p.files.length||!Array.isArray(p.changes)||!p.fields||
       p.fields!==p.changes.length||!Array.isArray(unchanged)||draft.size!==p.fields+unchanged.length)return false;
    const expected=new Map(draft),files=new Map();
    for(const [values,changed] of [[p.changes,true],[unchanged,false]]){
      for(const c of values){
        const d=c&&expected.get(key(c));
        if(!d||Object.keys(d).some(k=>d[k]!==c[k]))return false;
        expected.delete(key(c));
        if((c.after??null)!==expectedValue(d))return false;
        if(!changed){if(c.after!=null)return false;continue;}
        if(typeof c.after!=='string'||c.after===c.before||!/^x?\d+(\.\d+)?$/.test(c.after))return false;
        const entry=files.get(c.file)||{n:0,hash:c.file_revision};
        entry.n++;files.set(c.file,entry);
      }
    }
    for(const f of p.files){
      const entry=files.get(f?.file);
      if(!entry||entry.n!==f.fields||entry.hash!==f.original||!hash(f.copy)||f.original===f.copy||!natural(f.bytes)||!f.bytes)return false;
      files.delete(f.file);
    }
    return !files.size&&!expected.size;
  }
  const panel=`<section id="rate-copy">
    <div class="ry-row">
      <select id="ry-group" aria-label="参数类型"></select>
      <input id="ry-query" type="search" placeholder="搜索名称、ID 或参数" aria-label="搜索倍率条目">
      <select id="ry-source" aria-label="来源文件"></select>
      <button class="btn" id="ry-draft">查看草稿</button>
    </div>
    <div id="ry-help" class="help"></div>
    <div id="ry-scroll"><table class="v2-table">
      <thead><tr><th><input type="checkbox" id="ry-all" aria-label="选择所有筛选结果" title="勾选全部筛选结果，包含其他页"></th>
        <th>名称与来源</th><th>基础参数</th><th>原值</th><th>草稿</th><th>核对结果</th></tr></thead>
      <tbody></tbody></table></div>
    <div class="ry-row">
      <span id="ry-range"></span><button class="btn" id="ry-prev">上一页</button><button class="btn" id="ry-next">下一页</button>
      <span class="ry-space"></span>
      <select id="ry-mode" aria-label="容量计算方式" hidden><option value="scale">按倍率</option><option value="fixed">指定容量</option></select>
      <label id="ry-unit" for="ry-amount">倍率</label><input type="number" id="ry-amount" min="0.01" max="1000" step="any" value="1">
      <button class="btn" id="ry-commit">加入草稿</button>
    </div>
    <div class="ry-row ry-footer">
      <strong id="ry-count">草稿 0 项</strong><button class="btn" id="ry-undo">撤销</button><button class="btn" id="ry-redo">重做</button>
      <button class="btn" id="ry-clear">清空</button><span class="ry-space"></span>
      <button class="btn" id="ry-back" hidden>返回整合</button>
      <button class="btn soft" id="ry-resume" hidden>载入暂存</button>
      <button class="btn soft" id="ry-review">核对差异</button><button class="btn primary" id="ry-bundle">暂存到整合</button>
    </div>
    <div id="ry-status" role="status" class="help">正在读取本地 XML…</div>
  </section>`;
  function create({invoke,dialog,escape,xmlBundle,source}){
    let state=null;
    async function open(initial={}){
      dialog('倍率副本',panel);
      const host=document.getElementById('rate-copy'), el=k=>host.querySelector('#ry-'+k);
      const body=host.querySelector('tbody'),origin=source();
      const msg=(text,warn=false)=>{el('status').textContent=text;el('status').classList.toggle('gold',warn);};
      const inPlace=()=>host.isConnected&&origin===source();
      const busy=v=>{host.inert=v;host.setAttribute('aria-busy',String(v));};
      el('back').hidden=!initial.document;
      el('back').onclick=()=>xmlBundle.open();
      let data,points;
      busy(true);
      try{
        data=await invoke('get_rate_copy_catalog');
        if(!inPlace())throw Error('本地来源已变化，请重新打开。');
        if(!data?.ok)throw Error(data?.error||'无法读取倍率目录');
        points=catalog(data).points;
      }catch(e){
        if(host.isConnected){
          busy(false);
          for(const n of host.querySelectorAll('button,select,input'))n.disabled=n!==el('back');
          msg(e?.message||String(e),true);
        }
        return;
      }
      if(!state||origin!==state.origin)state={origin,choices:new Map(),undo:[],redo:[]};
      const session=state,valid=m=>[...m].every(([id,c])=>{
        const p=points.get(id);
        return p&&p.file_revision===c.file_revision&&p.id===c.id&&p.before===c.before;
      });
      const stale=!valid(session.choices);
      if(stale){session.choices=new Map();session.undo=[];session.redo=[];}
      else {session.undo=session.undo.filter(valid);session.redo=session.redo.filter(valid);}
      let matches=[],page=0,checked=new Set(),verified=null,outcome=new Map(),draftOnly=false;
      const refresh=xmlBundle.link(el('bundle'),()=>inPlace()?verified:null,msg);
      const group=()=>groups[Number(el('group').value)];
      const pickMode=()=>!draftOnly&&group()?.[1].includes('capacity');
      const setting=()=>pickMode()&&el('mode').value==='fixed';
      const fields=()=>group()?.[1]||[];
      const size=()=>matches.length;
      const notice=()=>data.warnings.length?' · 已跳过 '+data.warnings.length+' 份异常文件，首项为 '+data.warnings[0]:'';
      for(const [i,[title,types]] of groups.entries()){
        const count=data.rows.filter(r=>types.includes(r.field)).length;
        if(count)el('group').add(new Option(title+' · '+count,String(i)));
      }
      const target=groups.findIndex(g=>g[1].includes(initial.field));
      if([...el('group').options].some(o=>o.value===String(target)))el('group').value=String(target);
      let lastGroup=el('group').value;
      const draftOption=new Option('全部草稿','draft');
      draftOption.hidden=true;draftOption.disabled=true;
      el('group').add(draftOption);
      function controls(){
        const n=checked.size,total=session.choices.size;
        el('range').textContent=(size()?page*pageSize+1:0)+'–'+Math.min(size(),(page+1)*pageSize)+' / '+size()+' · 已选 '+n;
        el('prev').disabled=page===0;el('next').disabled=(page+1)*pageSize>=size();
        el('prev').hidden=el('next').hidden=size()<=pageSize;
        el('all').checked=!!n&&n===size();el('all').indeterminate=!!n&&n<size();el('all').disabled=!size();
        el('draft').textContent=draftOnly?'返回选项':'查看草稿';
        el('draft').disabled=!draftOnly&&!total;
        draftOption.textContent='全部草稿 · '+total;
        el('mode').hidden=!pickMode();
        el('amount').hidden=el('unit').hidden=draftOnly;
        el('unit').textContent=setting()?'容量':'倍率';
        el('amount').min=setting()?1:.01;el('amount').max=setting()?256:1000;
        el('amount').step=setting()?1:'any';
        el('commit').textContent=draftOnly?'移出草稿':'加入草稿';
        el('commit').disabled=!n;
        el('count').textContent='草稿 '+total+' 项';
        el('clear').disabled=!total;el('review').disabled=!total||!!n;
        el('undo').disabled=!session.undo.length;el('redo').disabled=!session.redo.length;
        refresh(!!n);
      }
      function render(){
        body.innerHTML=matches.slice(page*pageSize,(page+1)*pageSize).map((r,i)=>{
          const id=key(r),c=session.choices.get(id),out=outcome.get(id);
          return `<tr data-ry="${page*pageSize+i}">
            <td><input type="checkbox" aria-label="选择${escape(friendly(r))} 第 ${r.index+1} 条" ${checked.has(id)?'checked':''}></td>
            <td><b>${escape(friendly(r))}</b> · ${escape(r.id)}<small>${escape(r.file)} · 第 ${r.index+1} 条</small></td>
            <td>${escape(labels[r.field])}</td><td>${escape(r.before)}</td>
            <td>${c?(c.fixed?'指定 ':'× ')+escape(c.value):'—'}</td>
            <td class="${out?.after?'ry-ok':''}">${out?escape(out.after??'不变'):'—'}</td></tr>`;
        }).join('')||'<tr><td colspan="6">没有符合条件的条目</td></tr>';
        el('scroll').scrollTop=0;controls();
      }
      function filter(resetFiles=false){
        const rows=data.rows.filter(r=>draftOnly?session.choices.has(key(r)):fields().includes(r.field));
        if(resetFiles){
          const old=el('source').value,files=new Set(rows.map(r=>r.file));
          el('source').replaceChildren(new Option('全部来源 · '+files.size,''));
          for(const f of files)el('source').add(new Option(f,f));
          if(files.has(old))el('source').value=old;
        }
        const query=el('query').value.trim().toLowerCase(),file=el('source').value;
        matches=rows.filter(r=>(!file||r.file===file)&&(!query||
          [r.name,friendly(r),labels[r.field],r.id,r.field,r.file].join(' ').toLowerCase().includes(query)));
        checked.clear();page=0;
        el('help').textContent=draftOnly?'仅显示已加入的参数。勾选后可移出并重新核对。':
          group()[2]+' 整数四舍五入，表头勾选覆盖所有筛选页。';
        render();
      }
      function switchView(draft){
        if(!draftOnly)lastGroup=el('group').value;
        el('group').value=draft?'draft':lastGroup;
        draftOnly=draft;el('query').value='';el('source').value='';filter(true);
      }
      function change(next,record=true){
        if(record){session.undo=[...session.undo.slice(-9),session.choices];session.redo=[];}
        session.choices=next;outcome.clear();verified=null;
        if(draftOnly&&!next.size)switchView(false);else filter(draftOnly);
        msg(next.size?'已更新草稿，请核对差异。未暂存的改动只保留在本次会话。':'草稿已清空，整合中的暂存保持不变。');
      }
      el('group').onchange=()=>{lastGroup=el('group').value;el('mode').value='scale';el('amount').value='1';switchView(false);};
      el('source').onchange=el('query').oninput=()=>filter();
      el('mode').onchange=()=>{el('amount').value=setting()?'3':'1';controls();};
      el('draft').onclick=()=>switchView(!draftOnly);
      el('prev').onclick=()=>{page--;render();};el('next').onclick=()=>{page++;render();};
      el('all').onchange=()=>{checked=el('all').checked?new Set(matches.map(key)):new Set();render();};
      body.onclick=e=>{
        const row=e.target.closest('[data-ry]');
        if(!row)return;
        const box=row.querySelector('input'),id=key(matches[Number(row.dataset.ry)]);
        if(e.target!==box)box.checked=!box.checked;
        if(box.checked)checked.add(id);else checked.delete(id);
        controls();
      };
      el('commit').onclick=()=>{
        if(!inPlace())return msg('来源发生变化，请重新打开。',true);
        const next=new Map(session.choices),fixed=setting(),value=el('amount').value;
        if(!draftOnly&&!(fixed?capacity(value):amount(value)))
          return msg(fixed?'基础容量应为 1 至 256 的整数。':'请输入 0.01 至 1000 的倍率，最多 6 位小数。',true);
        for(const id of checked){
          if(draftOnly){next.delete(id);continue;}
          const {file,file_revision,index,id:name,field,before}=points.get(id);
          next.set(id,{file,file_revision,index,id:name,field,before,value,fixed});
        }
        if(next.size>data.limit)return msg('本次最多可核对 '+data.limit+' 项，请缩小选区。',true);
        change(next);
      };
      el('undo').onclick=()=>{session.redo.push(session.choices);change(session.undo.pop(),false);};
      el('redo').onclick=()=>{session.undo.push(session.choices);change(session.redo.pop(),false);};
      el('clear').onclick=()=>change(new Map());
      async function review(pending=null){
        if(!inPlace())return msg('来源发生变化，请重新打开。',true);
        busy(true);verified=null;outcome.clear();refresh(true);el('review').disabled=true;
        const before=session.choices,requested=pending||before;
        msg('正在按本地原值计算并复读副本…');
        try{
          const r=await invoke('preview_rate_copy',{choices:[...requested.values()]});
          if(!inPlace()||session.choices!==before)throw Error('本地目录或草稿已变化，请重新打开。');
          if(!r?.ok)throw Error(r?.error||'核对失败');
          if(r.read_only!==true||r.applied!==false||r.verified_rollback!==true||!checkDocument(r.document,r.unchanged,requested))
            throw Error('倍率结果与已选参数不一致。');
          if(pending){
            if(r.document.revision!==initial.document.revision||r.unchanged.length)
              throw Error('倍率暂存与本地复算结果不一致，未替换草稿。');
            if(pending!==before)change(pending);
            el('resume').hidden=true;
          }
          verified=r.document;
          const p=verified.project;
          for(const c of [...p.changes,...r.unchanged])outcome.set(key(c),c);
          switchView(true);
          msg((pending?'已从整合载入并核对 ':'已核对 ')+p.fields+' 处变化 · '+p.files.length+' 份 XML · '+r.unchanged.length+' 项不变。'+
            (pending?'选择上方参数类型可继续编辑，更新暂存后再导出。':'暂存后可进入整合导出，游戏目录保持不变。'));
        }catch(e){if(host.isConnected)msg(e?.message||String(e),true);}
        finally{if(host.isConnected){render();busy(false);}}
      }
      el('review').onclick=()=>review();
      busy(false);switchView(false);
      if(initial.document){
        const saved=initial.document,changes=saved.project.changes;
        const pending=new Map(changes.map(({after,...c})=>[key(c),c]));
        if(!pending.size||pending.size>data.limit||!valid(pending)||!checkDocument(saved,[],pending)){
          msg('倍率暂存与本地文件不一致，未载入。可返回整合另存留存原件。',true);
          return;
        }
        const same=pending.size===session.choices.size&&[...pending].every(([id,c])=>{
          const d=session.choices.get(id);
          return d&&Object.keys(c).every(k=>d[k]===c[k]);
        });
        if(!session.choices.size||same)await review(same?session.choices:pending);
        else{
          el('resume').hidden=false;
          el('resume').textContent='载入暂存 '+pending.size+' 项';
          el('resume').onclick=()=>review(pending);
          switchView(true);
          msg('现有草稿与整合暂存不同。载入将替换草稿，可撤销恢复。',true);
        }
      }else if(initial.field==='capacity'&&initial.fixed&&pickMode()&&capacity(initial.value)){
        el('mode').value='fixed';el('amount').value=String(initial.value);
        controls();
        msg('已带入全体基础容量，请手选要写入副本的参数。'+notice());
      }else if(stale)msg('本地文件已变化，旧倍率草稿已失效，请重新选择。'+notice(),true);
      else msg(data.files+' 份本地 XML · '+data.total+' 个参数。仅处理明确的文件字段，实际加载优先级与效果待验证。'+notice(),!!data.warnings.length);
    }
    return {open};
  }
  window.CTWRateCopy=Object.assign(create,{labels,fieldsForTrial});
})();
