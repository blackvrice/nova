# PERF-020-F · 파서와 HIR 생성

6c05c3b에서 AST 초기 용량을 토큰 수에 따라 최대 4096개까지 예약한다. HIR 생성 중에 심볼별 인덱스를 모으고 특수화로 추가된 인터페이스만 다시 검사한다. 직전 exports와 같은 conformance 최적화 빌드에서 5회씩 3세트를 측정했다. 단위는 ms, 값은 중앙값이다.

|호스트|항목|직전|현재|변화율|
|---|---|---:|---:|---:|
|windows|large_source/hir|1.8294|1.6007|-12.5%|
|windows|large_source/parse|1.0671|0.7696|-27.9%|
|windows|generic_ownership/hir|0.1913|0.2138|11.8%|
|windows|generic_ownership/parse|0.1357|0.1463|7.8%|
|windows|containers/hir|0.0803|0.0838|4.4%|
|windows|containers/parse|0.0340|0.0635|86.8%|
|windows|stdout_loop/hir|0.0566|0.0305|-46.1%|
|windows|stdout_loop/parse|0.0284|0.0226|-20.4%|
|linux|large_source/hir|0.6157|0.6155|-0.0%|
|linux|large_source/parse|0.3153|0.3342|6.0%|
|linux|generic_ownership/hir|0.0714|0.0681|-4.6%|
|linux|generic_ownership/parse|0.0355|0.0332|-6.5%|
|linux|containers/hir|0.0387|0.0319|-17.5%|
|linux|containers/parse|0.0204|0.0165|-19.5%|
|linux|stdout_loop/hir|0.0189|0.0223|17.8%|
|linux|stdout_loop/parse|0.0096|0.0123|29.2%|

[Windows](windows-frontend.json) · [Linux](linux-frontend.json)

기준 3회 최댓값을 후보 중앙값이 넘은 항목은 bf8d08b 대비 각각 23/49, 6/49, 3b82c4c 대비 24/49, 12/49, 직전 exports 대비 15/49, 21/49다. 기존 14개 중 Windows 대형 실행 파일 크기, 제네릭 객체 빌드, 컬렉션 타입 검사와 Linux 대형 HIR, 제네릭 IR 출력이 남았다. Windows 대형 입력의 개선을 모든 입력에 일반화할 수 없다. 기준을 유지하며 PERF-020을 열어 둔다.
