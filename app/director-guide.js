// All checks here are observations. Selecting a row can only focus the preview.
window.CTWDirectorGuide=(()=>{
  const worlds={Highland:'高地',PrimalCraft:'史前世界',TwoFortress:'双堡垒',Wonderwood:'奇幻森林'};
  const creatures={
    gargoyley:'石像鬼',beholder:'眼魔',zombie:'僵尸',zombie_boss:'僵尸首领',zombie_armorbreaker:'破甲僵尸',
    skeleton:'骷髅',skeleton_boss:'骷髅首领',skeleton_archer:'骷髅弓箭手',thrower_giant:'巨人投掷者',
    cave_goblin_green:'绿色洞穴哥布林',cave_beast_invasion:'洞穴野兽',orc:'兽人',orc_boss:'兽人首领',
    primal_dilophosaurus:'双脊龙',primal_gallimimus:'似鸡龙',primal_pterodactylus:'翼手龙',
    primal_pterodactylus_elite:'精英翼手龙',primal_raptor:'迅猛龙',primal_triceratops:'三角龙',
    ww_bee_wave:'巨蜂',ww_bullet:'飞弹虫',ww_mammoth:'猛犸',ww_mosquito_wave:'巨蚊',ww_toothy_wave:'利齿兽',ww_warrior:'森林战士'
  };
  function label(id){return Object.hasOwn(worlds,id)?worlds[id]:Object.hasOwn(creatures,id)?creatures[id]:id;}
  const name=id=>label(id)===id?id:label(id)+' · '+id;
  function catalog({data,selected,escape:esc,status}){
    const component=data.components.find(c=>c.name===selected)||data.components[0];
    const fields=component?.fields||[];
    const named=window.CTWWaveCopy.labels;
    const primary=['interval_days','start_level','spawns_max_count','start_population','spawn_interval','difficult_ratio'];
    const byName=new Map(fields.map(f=>[f.name,f]));
    const cards=primary.flatMap(k=>{
      const row=byName.get(k);
      if(!row)return [];
      const units={interval_days:' 天',start_level:' 级',spawns_max_count:' 只',start_population:' 只'};
      const num=Number(row.value);
      const value=k==='difficult_ratio'&&Number.isFinite(num)?Number((num*100).toFixed(3))+'%':row.value+(units[k]||'');
      return [`<div class="detail-key"><span>${esc(k==='interval_days'?'入侵间隔':named[k])}</span><b>${esc(value)}</b></div>`];
    });
    const extra=fields.filter(f=>!primary.includes(f.name));
    const choices=data.components.map(c=>`<option value="${esc(c.name)}" ${c===component?'selected':''}>${esc(name(c.name))}</option>`).join('');
    const rows=items=>[...items].sort((a,b)=>Number(b.weight)-Number(a.weight)).map(e=>{
      const id=e.monster||e.name;
      const where=String(e.exclude_planets||'').split(',').map(x=>x.trim()==='underground'?'地下世界':x).join('、');
      const notes=[e.necessarily?'必选':'',e.level==null?'':'等级 '+e.level,e.count==null?'':'数量 '+e.count,where?'不出现于'+where:''].filter(Boolean);
      return `<div class="detail-key"><div><strong>${esc(label(id))}</strong>${notes.length?' <span class="tag">'+esc(notes.join(' · '))+'</span>':''}
        ${label(id)!==id?'<small class="help">'+esc(id)+'</small>':''}</div><b>权重 ${esc(String(e.weight))}</b></div>`;
    }).join('');
    const groups=component?.populations||[];
    const enemies=groups.map(g=>`<h3>${g.group==='population_transport'?'运输单位':'本地图入侵怪物'} · ${g.entries.length} 种</h3>
      <div class="wave-catalog-list">${rows(g.entries)}</div>`).join('');
    const defaults=data.ratios.length?`<details ${groups.length?'':'open'}><summary>通用怪物列表 · ${data.ratios.length} 种</summary>
      <div class="wave-catalog-list">${rows(data.ratios)}</div></details>`:'';
    const warn=data.warnings?.length?'<p class="help gold">'+esc(data.warnings.join('、'))+'</p>':'';
    return `<div id="wave-catalog"><div class="wave-guide-head">
        <label class="field"><span>查看地图规则</span><select id="wave-catalog-component" ${component?'':'disabled'}>${choices||'<option>通用怪物列表</option>'}</select></label>
        <button class="btn soft" id="wave-catalog-copy" ${data.editable.length?'':'disabled'}>编辑规则副本</button></div>
      <p class="help">这些是本机游戏文件里的规则。选择地图只切换查看内容，不会改变本局，也不能预测下一波的确切阵容。</p>
      ${warn}${cards.length?'<div class="wave-guide-values">'+cards.join('')+'</div>':''}
      <p class="help">权重越高，符合条件时越容易被选中。标记为「必选」的怪物另有规则。</p>
      ${enemies}${defaults||(!enemies?'<p class="help">没有读到怪物列表。</p>':'')}
      <details class="wave-guide-files"><summary>来源和其他参数</summary>
        <div class="help">${esc(status)}${data.ratios.length?' · data/wave.xml':''}</div>
        ${component?'<div class="help wave-catalog-file">'+esc(component.file)+'</div>':''}
        ${extra.map(f=>`<div class="detail-key"><span>${esc(Object.hasOwn(named,f.name)?named[f.name]:f.name)}</span><b>${esc(String(f.value))}</b></div>`).join('')}
      </details></div>`;
  }
  async function inspect({invoke,dialog,escape:esc,layout,alive,focus}){
    const points=layout.plan.points.map(pair=>pair.slice());
    const {duration}=layout.plan,kind='waves';
    dialog('检查红门落点',`<section id="director-site-check"><p class="help">${points.length} 个落点 · 持续 ${duration} 秒 · 只检查，不会生成红门</p>
      <div role="status" id="site-conditions">正在读取本局地形和红门状态…</div><div id="site-list"></div></section>`);
    const host=document.getElementById('director-site-check'),summary=host.querySelector('#site-conditions');
    const list=host.querySelector('#site-list');
    const current=()=>host.isConnected&&alive()&&JSON.stringify(points)===JSON.stringify(layout.plan.points)&&duration===layout.plan.duration;
    const guard=()=>{
      if(!current())throw Error('落点或存档已变化，请重新预览。');
    };
    const checked=r=>{
      guard();
      if(!r?.ok)throw Error(r?.error||'无法读取本局波次，请刷新重试。');
      if(r.kind!==kind||r.pid!==layout.pid||r.read_only!==true||r.applied!==false||!r.token)throw Error('未能核对本局波次。');
    };
    try{
      const frame=await invoke('read_scene_review',{kind,token:null});
      checked(frame);
      if(frame.signature!==layout.signature)throw Error('地形来源已变化，请重新预览。');
      const request={action:'sites',signature:layout.signature,duration,points};
      const reply=await invoke('plan_scene_review',{kind,token:frame.token,request});
      checked(reply);
      const data=reply.result;
      if(frame.token!==reply.token||!Array.isArray(data?.points)||data.duration!==duration||data.points.length!==points.length||
         !data.points.every((p,i)=>p.col===points[i][0]&&p.row===points[i][1]))throw Error('本次检查与预览坐标不符，请重新预览。');
      const limits=[data.night!==true?'等待夜晚':'',data.enabled!==true?'本局红门未开启':'',
        !data.waiting?'当前波次尚未结束':''].filter(Boolean);
      let warned=0;
      list.innerHTML=data.points.map((p,i)=>{
        const notes=[p.clear===false?'方块占用或有标记':p.clear!==true?'地形未确认':'',
          p.support===false?'下方缺少支撑':p.support!==true?'支撑未确认':'',
          p.water>0?'水位 '+p.water:p.water!==0?'水位未确认':'',
          p.existing===true?'与现有红门重叠':p.existing!==false?'现有红门位置未确认':''].filter(Boolean);
        if(notes.length)warned++;
        return `<div class="director-site"><b>#${i+1}　(${p.col}, ${p.row})</b><span class="${notes.length?'gold':'ok'}">${esc(notes.join(' · ')||'空地，有支撑')}</span>
          <button type="button" class="btn small" data-site-focus="${i}">地图定位</button></div>`;
      }).join('');
      summary.textContent=(warned?warned+' 处需要留意':'未发现明显地形问题')+' · '+(limits.join(' · ')||'当前处于夜晚等待阶段');
      list.onclick=e=>{
        const b=e.target.closest('[data-site-focus]');
        if(!b)return;
        if(!current()){summary.textContent='预览已变化，请重新检查。';return;}
        host.closest('.dialog-overlay')?.remove();focus(points[Number(b.dataset.siteFocus)]);
      };
    }catch(e){
      if(!host.isConnected)return;
      list.replaceChildren();summary.textContent=String(e?.message||e);
    }
  }
  return {label,name,catalog,inspect};
})();
