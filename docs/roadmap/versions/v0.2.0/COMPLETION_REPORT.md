# 0.2.0 릴리스 검증 보고

**핵심 9개 항목 검증 완료, 릴리스 승인.** [원안](../../../development-v0.2/REQUIREMENTS.md)은 생산성, 객체 모델, 메모리, 도구와 배포를 15단계로 묶었다. [기존 진행표](../../../development-v0.2/ROADMAP.md)와 [현재 증거](../../CURRENT_STATUS.md)를 기준으로 구분한다.

| 범위|관측과 남은 작업 |
| ---|--- |
| LANG-001/002|정수 비트·시프트, 거듭제곱, 복합 11종, 정수 전후위 증감. 변수·필드·인덱스 경로까지이며 Property는 없다. |
| LANG-003/004|삼항, ?? 및 ??=, Copy 필드 안전 접근, raw와 보간. 소유 필드·메서드 안전 접근, 정수 최소 폭 구현. 사용자 변환 미완. |
| OOP-001/002|이전부터 struct, 단일 소유 class, 명시 init, public/private 및 일부 internal, 메서드 오버로드가 있다. 일반 protected와 상속은 확인되지 않는다. |
| TYPE-003/OOP-007|인터페이스 제약과 구현 검사는 있다. 기본 구현 충돌·확장 메서드는 별도 설계다. |
| OOP-003~006|자동 Getter/Setter, 사용자 연산자, 파생 toString/equals/hashCode, 임의 객체의 값 동등성·동일성 계약은 미확인. 기본형 비교나 Map 키 지원으로 대체 판정하지 않는다. |
| STD-001~004|Array와 Map·Span은 기존 기능이다. [List와 Array 호환 예](../../../../examples/array_new.nova)가 있다. 별개 저장 구조의 List, FixedArray 및 포괄적 Core 자동 import는 확인되지 않는다. print/println 및 stderr는 판본별 내장이다. |
| PKG-002/TOOL-002|기존 도구에 더해 템플릿, 이관·미리보기, 의존성 편집, watch, explain, 심벌 검색과 빠른 수정을 추가했다. 전체 §14.5 구현은 아니다. |

[이관표](TEST_PLAN.md)에 따라 9건의 이관을 승인받았다. 나머지 6건은 [기존 검증](../../../development-v0.2/CONFORMANCE_EVIDENCE.md)과 플랫폼 시험으로 관리한다. 이 결정은 성능이나 배포 승인을 포함하지 않는다.

통합 시험 8·11·14의 [추가 증거](../../../development-v0.2/CONFORMANCE_EVIDENCE.md)를 기록했다. List 소유권과 순회, 출력 함수 이름 충돌, 구판 런타임 서명을 검사한다. 내장 forEach는 불변 콜백 별칭을 추적해 같은 컬렉션의 변경 빌림과 충돌하면 N4201을 표시한다. Iterable 제약을 가진 여러 제네릭 함수가 두 매개변수를 직접 전달하는 경우에도 호출부에서 이 충돌을 표시한다. 중간 함수의 불변 방문자 별칭을 추적하고 기본값이 있는 인자를 생략한 호출도 검사한다. 스칼라 원소의 Array, List, Span, ReadOnlySpan에 직접 forEach를 호출하면 읽기 캡처와 별도 스칼라 변수 변경을 실행할 수 있다. 스칼라 또는 문자열 키와 값의 Map도 직접 호출에서 스칼라 읽기와 변경 캡처를 지원한다. Iterable 제약을 가진 제네릭 함수를 거쳐 스칼라 캡처를 전달하는 실행 예제도 추가했다. 같은 함수의 같은 매개변수로 다시 전달하는 직접 재귀에서는 현재 호출의 스칼라 캡처를 다시 빌린다. 상호 재귀에서도 이미 방문한 함수의 같은 매개변수로 돌아오면 기존 본문을 재사용한다. 재할당 가능한 별칭 추적과 전체 Prelude 검증은 남아 있다.

## 공통 기준 적용 · 3b82c4c

| 항목 | 검증 근거와 남은 결정 |
|---|---|
| 언어·타입·표준 API·도구 | [기능별 시험](TEST_PLAN.md)과 [원장](../../FEATURE_MATRIX.md)의 0.2 P0 9건. 안전 접근은 Copy 필드로 한정한다. |
| 메모리·오류·양 호스트 | Windows MSVC 941건, Linux GNU 946건이 전체 시험에서 통과했다. 별도로 각 호스트에서 native_profiles 5건을 실행했다. [후보 CI](https://github.com/blackvrice/nova/actions/runs/50573533873)에서 Miri, TSan, 소유권 sanitizer 통과를 확인했다. |
| 패키지·빌드·호환성 | Linux에서 v0.1.0과 후보로 compatibility.sh를 실행했다. 11개 입력의 debug와 release, 진단 JSON, 오프라인 잠금 파일, 캐시 미적중·적중과 정리를 확인했다. |
| C ABI·실사용 | [C 소비자와 서명 대조](../../../development-v0.2/CONFORMANCE_EVIDENCE.md) 및 examples/packages/app의 result42 출력 확인. 새 디버거 기능은 0.2 P0에 포함되지 않는다. |
| 문서·배포 | README, 로드맵, 0.2 문서의 로컬 링크를 검사했다. 아래 4ba18c0의 별도 검증에서 깨끗한 환경의 설치·실행·제거 시험을 통과했다. |
| 성능 | [측정 자료](../../../../tools/tests/baselines/3b82c4c/README.md)에서 Windows 6건, Linux 8건을 0.2.0에 한해 승인했다. |

승인된 범위 이관은 [시험별 표](TEST_PLAN.md)에 한정한다. 태그와 공개 배포는 별도로 결정한다.

## REL-001 · 검증된 배포 후보

4ba18c0de850a438bfe3afc56b134588caf64a05의 [일반 CI](https://github.com/blackvrice/nova/actions/runs/50574133325)와 [후보 검증 10개 작업](https://github.com/blackvrice/nova/actions/runs/50574133418)이 모두 통과했다. 성능 측정본 3b82c4c와 컴파일러 입력은 동일하고, 판본 정보 검증 도구와 문서·측정 자료가 바뀌었다. [검증 로그](https://github.com/blackvrice/nova/actions/runs/50574133418/job/156057648564)의 SHA-256은 해당 실행에서 시험한 압축 파일에만 적용한다.

| 파일 | SHA-256 |
|---|---|
| nova-linux-x64-gnu.tar.gz | `c5ab8232247d798a1daccae8a6891d1e9a5e3d2d857a3755d0d4fac4c139c4de` |
| nova-windows-x64-msvc.zip | `c5c90a3102bb2d09bdeaa1e875847d66c17e457458eb014c729887b0f4b3e42f` |

프로젝트 소유자가 v0.2.0에 한해 성능 기준 초과 14건을 승인했다. 기준은 유지하며 [0.3 최적화 작업](../v0.3.0/TASKS.md#perf-020)으로 추적한다. Linux 단계 분리 실험은 최초 결과를 대체하지 않는다.
