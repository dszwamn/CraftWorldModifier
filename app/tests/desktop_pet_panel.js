(() => {
  if (window !== window.top) return;
  const settings=__PET_TEST_SETTINGS__;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s);
  const cards=()=>[...document.querySelectorAll('[data-live-pet]')];
  const check=(ok,reason)=>{if(!ok) throw Error(reason); result.checks++;};
  const wait=async(condition,reason)=>{
    const end=performance.now()+30000;
    while (!condition()) {
      if (performance.now()>end) throw Error(reason+' '+(q('#pet-generation-note')?.textContent||''));
      await new Promise(resolve=>setTimeout(resolve,60));
    }
  };
  const read=async()=>{
    const data=await window.__TAURI__.core.invoke('get_pet_houses');
    check(data.ok && data.pid===settings.pid && data.world_session===settings.world,'当前世界不匹配');
    check(data.direct_only && data.spawn_gate?.explored===true && !data.pending_error,'主门或上次请求未确认');
    return data;
  };
  const pickLocation=async before=>{
    const [x,y]=settings.target;
    const source=await window.__TAURI__.core.invoke('get_pet_spawn_map',{pid:settings.pid,world_session:settings.world});
    check(source.ok && source.world_session===settings.world && source.pid===settings.pid,'未读取本局地图');
    result.available=source.available;
    result.target=settings.target;
    check(Math.max(Math.abs(x-before.spawn_gate.col),Math.abs(y-before.spawn_gate.row))>=12,'对照点离主门太近');
    check(source.terrain[y*source.width+x]==='+','指定位置无法站立，未生成');
    check(q('#pet-pick') && !q('#pet-pick').hidden && !q('#pet-pick').disabled,'地图选点按钮不可用');
    const open=async()=>{
      q('#pet-pick').click();
      await wait(()=>q('#pet-map-canvas')||q('#pet-map-picker')?.textContent.includes('失败'),'选点窗口未打开');
      check(q('#pet-map-canvas'),q('#pet-map-picker')?.innerText);
    };
    const fill=(col,row)=>{
      for(const [id,v] of [['x',col],['y',row]]) {
        const input=q('#pet-point-'+id);
        input.value=v;input.dispatchEvent(new Event('input',{bubbles:true}));
      }
    };
    await open();
    const dialog=q('#pet-map-picker').closest('.dialog');
    check(dialog.clientHeight>=dialog.scrollHeight-2 && dialog.clientWidth>=dialog.scrollWidth-2,'选点窗口超出可见区域');
    const gateReady=()=>!q('#pet-point-use').disabled && q('#pet-point-use').textContent==='使用主门'
      && q('#pet-point-feedback').textContent.includes('默认从主传送门生成');
    check(gateReady(),'首次打开坐标留空时应使用主门');
    fill('',y);check(q('#pet-point-use').disabled,'只填 Y 不应生成');
    fill(x,'');check(q('#pet-point-use').disabled,'只填 X 不应生成');
    fill(0,0);check(q('#pet-point-use').disabled,'数字零不是空坐标');
    fill('','');check(gateReady(),'清空两项时应恢复主门');
    fill(-1,y);check(q('#pet-point-use').disabled,'越界点可确认');
    fill(x,y+1);check(q('#pet-point-use').disabled,'地面块可确认');
    const canvas=q('#pet-map-canvas'), box=canvas.getBoundingClientRect();
    const scale=Math.min(canvas.clientWidth/source.width,canvas.clientHeight/source.height);
    const clientX=box.left+box.width/2+(x+.5-source.width/2)*scale;
    const clientY=box.top+box.height/2+(y+.5-source.height/2)*scale;
    canvas.dispatchEvent(new MouseEvent('click',{clientX,clientY,bubbles:true}));
    check(Number(q('#pet-point-x').value)===x && Number(q('#pet-point-y').value)===y,'地图像素和格坐标不符');
    check(!q('#pet-point-use').disabled,'目标格不能确认 '+q('#pet-point-feedback').textContent);
    q('[data-zoom="in"]').click();
    check(!q('[data-zoom="out"]').disabled,'缩放无效');
    q('[data-zoom="reset"]').click();
    check(!q('#pet-point-use').disabled,'缩放丢失位置');
    q('#pet-point-use').click();
    check(!q('#pet-map-picker') && q('#pet-birth').textContent.includes('地图 ('+x+', '+y+')'),'没有保存指定位置');
    if (!settings.generate) {
      await window.CTWLive.refresh();
      check(q('#pet-birth').textContent.includes('地图 ('+x+', '+y+')'),'刷新时位置丢失');
      await open();
      fill(-1,y);
      q('#pet-map-picker [data-action="close-dialog"]').click();
      check(!q('#pet-map-picker') && q('#pet-birth').textContent.includes('地图 ('+x+', '+y+')'),'取消选点改变了已有选择');
      await open();
      fill('','');
      check(gateReady(),'自定义位置清空后未显示主门');
      q('#pet-point-use').click();
      check(!q('#pet-map-picker') && q('#pet-birth').textContent.includes('主传送门') &&
        q('#pet-gate').hidden && !q('[data-v2="spawn-pets"]').disabled,'清空后未恢复默认生成');
      await open();
      fill(x,y);
      check(!q('#pet-point-use').disabled,'手填两个有效坐标时无法确认');
      q('#pet-point-use').click();
      check(q('#pet-birth').textContent.includes('地图 ('+x+', '+y+')'),'手填坐标没有传到宠物页');
      q('#pet-gate').click();
      check(q('#pet-birth').textContent.includes('主传送门') && q('#pet-gate').hidden,'恢复主门失败');
      const current=await read();
      check(current.pet_count===before.pet_count && current.pets.every(r=>before.pets.some(p=>p.address===r.address)),
        '选点期间有宠物变化');
    }
  };
  const checkSaveBadges=async data=>{
    const button=q('[data-play-record="pets"]');
    await wait(()=>button&&!button.hidden&&!button.textContent.includes('正在核对'),'未显示宠物存档状态');
    const record=await window.__TAURI__.core.invoke('get_recent_play_record',{
      topic:'pets',expected_pid:data.pid,expected_world_session:data.world_session});
    if(record.ok)check(record.source==='current_save'&&record.pid===data.pid&&
      record.world_session===data.world_session&&Array.isArray(record.data?.pets),'未绑定当前世界');
    const stored=record.ok?new Map(record.data.pets):null;
    for(const card of cards()){
      const pet=data.pets.find(p=>p.address===card.dataset.livePet);
      check(pet&&pet.pet_type===card.dataset.species&&card.querySelector('.tag')?.textContent.endsWith('#'+pet.serial),
        '保存标记未对应原卡片');
      const expected=!stored?'unknown':stored.get(pet.serial)===pet.pet_type?'saved':'live-only';
      check(card.querySelector('[data-pet-save]')?.dataset.petSave===expected,'卡片保存状态不符 #'+pet.serial);
    }
    result.save=record.ok?{slot:record.slot,file:record.file,count:stored.size}:{error:record.error};
  };
  const run=async()=>{
    await wait(()=>window.CTWLive && window.navigate && window.designState,'未完成初始化');
    window.navigate('creatures','pets');
    await window.CTWLive.refresh();
    const button=()=>q('[data-v2="spawn-pets"]');
    await wait(()=>button() && !button().disabled && q('#pet-kind')?.options?.length===4,'宠物生成按钮不可用');
    const before=await read();
    const visible=before.pets.filter(p=>p.explored===true);
    result.surface=visible.length;
    result.other=before.pet_count-visible.length;
    result.gate=before.spawn_gate;
    check(q('#pet-kind').options[0].textContent==='青蛙人','青蛙人名称不正确');
    check(q('#pet-kind').options[1].textContent==='猫头鹰宠物','猫头鹰名称不正确');
    check(q('#pet-birth').textContent.includes(before.spawn_gate.col+', '+before.spawn_gate.row),'出生点不一致');
    check(q('.pet-houses').hidden && button().getBoundingClientRect().width>100,'生成面板显示异常');
    check(cards().length===visible.length && visible.every(p=>cards().some(c=>c.dataset.livePet===p.address)), '默认显示与已探索名单不一致');
    check(cards().every(c=>(c.dataset.species!=='basilisk_pet' || c.textContent.includes('青蛙人')) && !/\.\d{5}/.test(c.textContent)), '仍有旧名称或浮点尾数');
    if (settings.target) await pickLocation(before);
    if (!settings.generate) {
      if (result.other) {
        q('[data-pet-fold]').click();
        check(cards().length===before.pet_count,'展开后列表不完整');
        await checkSaveBadges(before);
        for (const card of cards()) {
          const at=Number(card.querySelector('[data-pet-locate]')?.dataset.petLocate);
          check(before.pets[at]?.address===card.dataset.livePet,'筛选后定位到了其他宠物');
        }
        q('[data-pet-fold]').click();
        check(cards().length===visible.length,'折叠后显示错误');
      }else await checkSaveBadges(before);
      const count=q('#pet-count');
      count.value='0';
      check(!count.validity.valid,'未校验数量');
      count.value='1';
      if (visible.length) {
        q('[data-pet-locate]').click();
        await wait(()=>window.designState.page==='map','宠物定位未打开地图');
        window.navigate('creatures','pets');
        await wait(()=>q('[data-pet-panel]'),'无法从地图返回');
      }
      q('[data-go="creatures"][data-view=""]').click();
      await wait(()=>window.designState.v2View==='' && window.designState.page==='creatures','无法返回居民列表');
    } else {
      const input=q('#pet-kind');
      input.value='catowl_pet';
      q('#pet-count').value='1';
      check(input.value==='catowl_pet' && !button().disabled,'数量或种类选择失败');
      // No fallback, retry, direct invoke or automatic removal in this test.
      button().click();
      check(button().disabled,'请求未互斥');
      await wait(()=>['confirmed','error'].includes(q('#pet-generation-note')?.dataset.result),'宠物生成超时');
      result.message=q('#pet-generation-note').textContent;
      check(q('#pet-generation-note').dataset.result==='confirmed',result.message);
      const created=q('[data-live-pet][data-recent]');
      check(created && created.dataset.species==='catowl_pet','新增卡片未标识');
      result.created=created.dataset.livePet;
      const after=await read();
      const added=after.pets.filter(row=>!before.pets.some(p=>p.address===row.address));
      check(added.length===1 && added[0].address===result.created && added[0].explored,'新增宠物身份或所在区域不一致');
      result.position=[added[0].map_col,added[0].map_row];
      if (settings.target) {
        check(result.position.every((value,i)=>Math.abs(value-settings.target[i])<=3),'实际位置偏离目标');
        check(result.message.includes(settings.target.join(', ')),'出生点回执错误');
        check(before.spawn_gate.col===after.spawn_gate.col && before.spawn_gate.row===after.spawn_gate.row,'主门位置发生变化');
      }
      result.hp=added[0].hp;
      result.total=after.pet_count;
      check(after.pet_count===before.pet_count+1,'活动宠物数量变化异常');
    }
    check(!window.__CTW_ERRORS?.length,'出现脚本错误 '+window.__CTW_ERRORS?.join(' '));
    result.ok=true;
  };
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{
    result.error=String(e?.message||e);
    result.panel=q('[data-pet-panel]')?.innerText?.slice(0,280);
  }).finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();
