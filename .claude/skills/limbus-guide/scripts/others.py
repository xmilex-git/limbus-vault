# 인격: 공식명 -> (수감자, 소속, 키워드, 약칭, 아이콘id or None)
I = {
 '새벽 사무소 해결사 파우스트': ('파우스트','새벽 사무소','화상·진동',['던파우','새벽파우','던파','새파우','유파우'],'_UwKc00OWsol9dUZGI97g5Kmmf5t2E2xh1Pc4LMlypEJHoctS3Pr3R16JhAlZ_RCkqeq_G9K9xvAxKR5bUNcUEkqFqCjjKMkvVAZe2mHrBRyAoAcmk5ui27HOJkDQDyiYJySk8ds9eKHVTdTElC-KQ.webp'),
 '새벽 사무소 대표 그레고르': ('그레고르','새벽 사무소','화상·진동',['살바그렉','새벽그렉','던그렉','새그렉'],'HUbx_CB3e5mI2R30N9sUKUXDmKpw2Rzpa9dDWW40_GjrwXr_8QiByOto_jBxirSmhOV4paJC0qxfC5tNnZlDUvY8oOiVJrLfMj7xX1V-oogIBTtz_sQCzGL31pNejLl-QnrXsmBsusyi_uRA92BBFQ.webp'),
 '새벽 사무소 해결사 싱클레어': ('싱클레어','새벽 사무소','화상 (진동 미사용)',['런싱','새벽싱클','새싱'],'KyegaFFtNI3BPvRJ6u4Ieeh62FGnjbhmEb2NW3c1Uf3sCfD05Pn1jqR4ZEKj-Fm_LX0UTLyJS0KOmvYsi45NDD2rI3_H5sXgpmmFwJMcgvWn8VaGDbRUGHyv7JO9DC3WdNvdLdeJmv7mCZYY8qdvFg.webp'),
 '동부 엄지 카포 IIII 뫼르소': ('뫼르소','엄지','진동·화상 (탄환)',['뫼횡','카포뫼','엄뫼','카포 뫼르소'],'-2SE4w7Rpp5Lon1_0GRhWHj9agX5SjZJS7cjd3Wrf5HxBjMJbLZtJcFR0RRa7ijpBikLOkPv4l_LdhsnbK8aUC4XclAU72ul18x1uuTRtvZVa4wSsq5mopwk1rCaWQyuPjT35epfJMmc35m201EHUQ.webp'),
 '거미집 엄지 제자 히스클리프': ('히스클리프','엄지','진동·화상 (탄환)',['히치오','엄지히스','엄히스'],'6FbSQl5zEW--MrSWixyX35ejIUHQyD_nLTlTdSi-AFDMGriRQZv5R9Lj2Irf1cRosp6zEdX0vqfQ3e35MtMTCOw1taDxwwtXsz8hOFVmYVr-k6Rwc1rgd0MlUqHOuGVI0tJDEK-44uFfYK8BxN22Ww.webp'),
 '거미집 엄지 아비 로쟈': ('로쟈','엄지','진동·화상 (탄환)',['로렌치나','엄지로쟈','엄쟈','엄지아비로쟈'],'9ALyYE8tFxsY9hifS6B9nyP6Qp84EVXnOpIY3mkb6eJ-XTYFXIdxoU5akdpSXJVQIOk8H5BXSNr40NzyhS5DV2OCMXYZmfr26DrTsClJQ_kHeaBQJoHLDK9DQk6shDUrN0Jca4sTZlt_Ve5lVvvm2w.webp'),
 '동부 엄지 솔다토 II 싱클레어': ('싱클레어','엄지','진동 (탄환)',['엄준싱','엄싱'],'narU3W-xRREpms39hevwWK3zjp4dnC2MPu7VMBp6e7cN1aAddQhEcp_vi-tTpu-v5sXyUlEAhlOMWUEpZSWzBVFS955ILznOdDmETnNPFuIQT-kfKnRbfYnuOjhSQon0w3MCfWiawZzf7rrQQ6gWqA.webp'),
 '거미집 중지 아비 오티스': ('오티스','중지','출혈·타격',['중지 오티스','오티아스','아비 오티스','중티스'],'hXPjyfZ2NDdMhn6w9uWQlwBbA3OMLWR_czsyQUvqV6r7tAUNohcbIxsrShl9RiI88sXLZI6cgjFArOUm2CagR3Cv1_9qtKzBjJmAcDSrgzjeuTtabZDBkKA9ZlT9VLAeKgLMsS8nVkFxSY8dsY1xjQ.webp'),
 '중지 작은 형님 히스클리프': ('히스클리프','중지','출혈·타격',['중지 히스','중히스','히카르도','형님 히스'],'0lYqbXISPKofyhf2glMRp4A6NAbukJpMSnIKevqtbmp00toAeBJUQoxYEKBuN46RrI-x5pn3q8CX2rVBsDqPi1y0laWFjfONKgO-uLtNcIF8ZzmsIPwaXqrjF2_KYVWVVmuMPChC8LH_fpk9q-_mDQ.webp'),
 '중지 작은 아우 싱클레어': ('싱클레어','중지','출혈·타격',['중지 싱클','중싱','아우 싱클'],'YZh9oR-2nMuMTyWMs6DT3Jv9pGcxouaDFOs5XCgmck0CjH2JUOFz_qq3NFw0Bn1ptyk--AggUccy6HFcHRYlYIuTTg8EEmuVgVR1gp2RP3YWrgVq9CGT_HHIgu8TAuGBdJM5fCeyyJLbHxFJ4QbtOA.webp'),
 '거미집 중지 제자 이스마엘': ('이스마엘','중지','출혈·타격',['중지 이스','키라마엘','제자 이스'],'LCLc2EVkw7jlMYWto-pVCOIEGaeXdTaSsCXEHOummeHlbGd8Kb7hEe19uSwZ2sYZPbtgy3_sjCTQRA_II0-4YJdW9NhNba_WDMDTePBP-Fhlwi2jDgQTvK7LxELN2WZebOZ8EJ21ixvT12g_S8MsjQ.webp'),
 '중지 작은 아우 뫼르소': ('뫼르소','중지','출혈·타격',['중지 뫼르소','중뫼'],'_nbZBa0dO8s0qedq0CnKziOCe0CJTUsuNvv6atQG8ITe2bkk-V0t2x-4suT2PhsPjTcer9nWr8zM_UMsJQgWm7NIgJAMWmczR6b4gvvdlyPKoIQu2bMJ_6nX9r4WwyXzNlRMZKqP18OYeD46eIikMg.webp'),
 '중지 작은 아우 돈키호테': ('돈키호테','중지','출혈·타격',['중지 돈키','중돈'],'Ql-u68hCS6qURMw8RIVFpZznMdPh3vOe6W22TUbuGNKiYkNjhMxg4zPzFh31v5E6TZtMacYZAqPIlWaJTrRldOw4CuAFHiQWnRHgixbdxn5Y7IwzF7P95-lK7mBxZBM_1eNflzZypvVNH13mJc9AWA.webp'),
 '오트쿠튀르：：르누아르 브랜드 매니저 돈키호테': ('돈키호테','르누아르','충전·진동',['매돈','르누아르 돈키','매니저 돈키'],'oce_jmZ66kX-N71DM01loci2sgXfI6mndHeRK7ORqpIa6AL8dRRmYRp_9Y_IAkU7OxSS-NycLgIhZpoLkeCEsEszopyfSO0xDaHvcj2Qm2GvHqI1dHcqIJsrb7aX9wmg-kSRvzNI4zu8m8sbDRccWg.webp'),
 '오트쿠튀르：：르누아르 B3F 건조장 이상': ('이상','르누아르','충전·진동',['통상','르누아르 이상','건조장 이상'],'q7R0Wf2aRvOqgwNtINIMAigyUlnGOgSgD_W2QeUOuoAXUuIVcHqUqa94h7ENDdIcVcrw814jDT5GqJRz5iJayD6wuy60tfDcaROgtIk6aIaXzwuaSMOHzv-krTO0OuTmj9LC9kS927T8B5_eRYYhZg.webp'),
 '오트쿠튀르：：수선실 로쟈': ('로쟈','르누아르','충전·진동',['수쟈','수선실 로쟈','르누아르 로쟈'],'qd2vXUAxAKzk1vPZEY-SS8WflWrKT_4-548k43nm0btVjP4XqVdfsaQUhCENyMer-iq6Aw-Eipy7Yv7g9CsNvvr9ZK1gTJQeBEK48tEy8jWC9RW2pV45IcvMFjJk1LB9YL_4FO3VSDSwSphQrz860A.webp'),
 '오트쿠튀르：：르누아르 신발관 료슈': ('료슈','르누아르','충전·진동',['신슈','신발관 료슈','르누아르 료슈'],'AQ4kVWi6BKZle79Aiyhg8ommlpZYCxG5GsKTpbb1cFVfKGVy8vDpvnYbS3KS_HlFQjzLXmD-H7NFrWD1HCVdsDJ49gVIVWeosuuHrK1gXYjes7zl1T_lORusJJECqOGeALDGCmGDWY8tUBmfQX8zEQ.webp'),
 '오트쿠튀르：：르누아르 3F 방송실 홍루': ('홍루','르누아르','충전·진동',['방루','플루','방송실 홍루','르누아르 홍루'],'IMU7dZt6zMXiMnH3cbyh8W9eVZ9Y5esTG9zJxnoR1cKQNPax26S8FHZj-_pG2Tym6eFeyoLRcGrbw07hSqhXmBoj3-zHbOwsvVhJoZrFKNaeCAdLl4HVjywQXH1f8hp1qIZrh-ycfJ6YX9zkVkwQfg.webp'),
}
# 이벤트: 공식명 -> (약칭, 선택지 [(번호, 문구, 결과)], 출처메모)
E = {
 '아파하는 테디': ([], [(1,'못을 뺀다','색욕·우울 판정 성공 시 출혈 기프트 (늘어붙은 쇠말뚝)'),(2,'반창고를 붙여준다','모든 아군 체력 10 회복'),(3,'수감자들을 안아준다','전투 발생, 승리 시 출혈 기프트 2종 (늘어붙은 쇠말뚝·덧붙인 반창고)')]),
 '박혀오는 천국': (['파고드는 천국'], [(1,'눈을 감는다','범용 기프트 (대기만성형 타투)'),(2,'마주한다','나무위키에 기프트 표기 없음')]),
 '꿈꾸는 전기양': ([], [(1,'케이블을 끊는다','참격 기프트 (꿈을 꾸는 전기양)'),(2,'케이블을 하나 더 연결한다','질투 죄 없는 인격 정신력 피해 15')]),
 '차원궤도안정기': (['차원굴절','묶여 있는 것들'], [(1,'묶여 있는 것들이 불쌍하다','탐식·분노 판정 성공 시 편성 인격 레벨 +2'),(2,'묶여져버린 것이 불쌍하다','탐식·질투 판정 성공 시 범용 기프트 (디스크 파편)')]),
 '지난 날의 침낭': (['네뷸라이저'], [(1,'호흡기를 입에 물어준다','오만·우울 판정 성공 시 호흡 기프트 (네뷸라이저)'),(2,'그저 지켜본다','나무위키에 기프트 표기 없음')]),
 '내일의 표정': (['수줍은 오늘의 표정','오늘의 표정'], [(1,'웃으면 된다고 생각해','나무위키에 기프트 표기 없음'),(2,'아무 표정도 짓지 마','타격 기프트 (오늘의 표정)'),(3,'울고 더 울어서 가라앉아','나무위키에 기프트 표기 없음')]),
 '하늘 지시관의 보좌': (['하늘의 지시관'], [(1,'나는 죽음을 지시한다','나태·질투 판정 성공 시 모든 아군 체력·정신력 24 회복, 실패 시 36 피해'),(2,'나는 삶을 지시한다','색욕·탐식 판정 성공 시 코스트 60'),(3,'그 무엇도 지시하지 않는다','우울·오만 판정 성공 시 침잠 기프트')]),
 '탱고': (['헬스 치킨 탱고','양념장 이벤트'], [(1,'사실대로 이야기해준다','색욕 판정 14 이상'),(2,'모른 척 한다','기프트 획득 (탱고 닭양념장)'),(3,'은근슬쩍 힌트를 준다','50% 확률로 기프트 (날카로운 실과 바늘)')]),
 '글귀 이후': (['구겨진 문','LCB 정기검진 문','사원증 이벤트'], [(1,'작전 승인 카드로 문을 연다','범용 기프트 (작전 승인 카드 보유 시에만 선택 가능)'),(2,'억지로 문을 연다','분노·질투 판정 14 이상 성공 시 범용 기프트 (림버스 컴퍼니 소속 보정 +7)'),(3,'지나친다','효과 없음')]),
 '알리우네': (['알리우네 복도','호박색 어스름 복도'], [(1,'직원들을 구하러 간다','다음 선택지로 이어짐: 패닉에 빠진 직원들도 구한다 → 괴물을 제압한다 / 돌아간다, 또는 이번에는 포기한다. 어느 쪽이든 침잠 기프트'),(2,'직원들을 포기한다','효과 없음')]),
}
