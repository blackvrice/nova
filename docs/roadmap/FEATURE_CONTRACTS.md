# 기능별 시나리오와 소스

사용 예는 입력 조각 또는 시험 상황이다. 미래 동작은 모두 Proposed다. 부정 예의 결과가 실행 오류이면 컴파일 성공 후 관측하고 편집기·배포 실패에는 컴파일 오류를 만들지 않는다. 아래 경로는 수정 후보이며 기능 존재의 근거로 단독 사용하지 않는다.

## 0.1.0 · 기반 계약

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| COMP-001 END 정규화와 Pratt 결합|`중첩 괄호`|`닫히지 않은 식`|오류 span 복구|[scanner.rs](../../crates/nova-lexer/src/scanner.rs) [parser.rs](../../crates/nova-parser/src/parser.rs) [lib.rs](../../crates/nova-ast/src/lib.rs) |
| TYPE-001 지역 추론과 alias, 명시 변환|`let x=1`|`let x=x`|초기화 전 이름 거부|[lib.rs](../../crates/nova-resolve/src/lib.rs) [lib.rs](../../crates/nova-typecheck/src/lib.rs) |
| TYPE-002 합 타입과 구조 분해|`일치하는 모든 변형`|`누락된 변형`|비포괄 패턴 거부|[enums.rs](../../crates/nova-typecheck/src/enums.rs) [nested_patterns.rs](../../crates/nova-typecheck/src/nested_patterns.rs) |
| TYPE-003 명목 제약과 특수화|`제약을 구현한 인수`|`필수 메서드 누락`|제약 위치 진단|[generics.rs](../../crates/nova-typecheck/src/generics.rs) [interfaces.rs](../../crates/nova-typecheck/src/interfaces.rs) |
| TYPE-004 문맥 서명과 캡처|`타입이 정해진 콜백`|`모호한 오버로드`|후보 동률 거부|[closures.rs](../../crates/nova-typecheck/src/closures.rs) |
| ERR-001 성공값 추출과 오류 전파|`같은 오류 타입`|`다른 오류 타입`|오류 경로에 성공값 접근 없음|[sums.rs](../../crates/nova-typecheck/src/sums.rs) |
| MEM-001 이동과 Copy, Drop 분리|`명시적 clone`|`이동 후 읽기`|두 번째 읽기 거부|[arrays.rs](../../crates/nova-typecheck/src/arrays.rs) [validate.rs](../../crates/nova-mir/src/validate.rs) |
| OOP-001 값과 단일 소유자, 접근 제어|`공개 필드 생성`|`외부 private 접근`|비공개 후보 제외|[initializers.rs](../../crates/nova-typecheck/src/initializers.rs) |
| OOP-002 이름·기본 인수와 수신자 검사|`유일한 정확 일치`|`동일 비용 후보`|선언 순서와 무관한 진단|[overloads.rs](../../crates/nova-typecheck/src/overloads.rs) |
| COMP-002 정리와 효과를 명시|`정상 반환`|`깨진 블록 참조`|검증기에서 거부|[lower.rs](../../crates/nova-mir/src/lower.rs) [validate.rs](../../crates/nova-mir/src/validate.rs) |
| COMP-003 객체와 링크|`호스트 타깃`|`잘못된 도구 버전`|실행 전 도구 오류|[object.rs](../../crates/nova-codegen-llvm/src/object.rs) |
| RT-001 checked 산술 및 종료|`경계 내 덧셈`|`최댓값 초과`|원래 연산 위치에서 중단|[lib.rs](../../crates/nova-runtime/src/lib.rs) |
| STD-001 소유 컬렉션과 뷰|`values[0]`|`범위 밖 인덱스`|잘못된 접근 중단|[arrays.rs](../../crates/nova-typecheck/src/arrays.rs) |
| ASYNC-001 작업자와 순서 검사|`Acquire 읽기`|`Release 읽기`|잘못된 순서 오류|[atomic.rs](../../crates/nova-runtime/src/atomic.rs) |
| PKG-001 경로와 Git 고정, lock|`캐시된 커밋`|`오프라인 미보유`|네트워크 없이 실패|[graph.rs](../../crates/nova-driver/src/package/graph.rs) |
| TOOL-001 소스와 예제 검사|`포맷 두 번`|`파싱 실패`|실패한 파일 보존|[format.rs](../../crates/nova-cli/src/format.rs) [lint.rs](../../crates/nova-cli/src/lint.rs) |
| FFI-001 외부 함수와 허용 타입|`고정 폭 스칼라`|`관리 객체 직접 노출`|ABI 검사 거부|[foreign.rs](../../crates/nova-typecheck/src/foreign.rs) |

## 0.2.0 · 생산성 수렴

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| LANG-001 정수 폭과 우선순위|`1 << 2`|`폭 이상의 이동`|위치 포함 panic|[const_eval.rs](../../crates/nova-typecheck/src/const_eval.rs) |
| LANG-002 기존 저장 위치를 한 번 계산|`가변 정수 i++`|`let에 ++`|불변 쓰기 거부|[lower.rs](../../crates/nova-mir/src/lower.rs) |
| LANG-003 Copy 필드와 지연 분기|`full?.x ?? 0`|`소유 필드 이동`|대체식 중복 실행 없음|[sums.rs](../../crates/nova-typecheck/src/sums.rs) |
| LANG-004 중괄호와 원문 보존|`$"값 {n}"`|`미종결 raw`|호출 순서와 원문 바이트 일치|[scanner.rs](../../crates/nova-lexer/src/scanner.rs) [lib.rs](../../crates/nova-hir/src/lib.rs) |
| STD-002 스트림과 줄바꿈|`println()`|`print()`|빈 print 거부|[lib.rs](../../crates/nova-runtime/src/lib.rs) |
| TOOL-002 UTF-16 심벌 검색과 추천|`미저장 이름 검색`|`오래된 버전 편집`|최신 버전만 제시|[lsp.rs](../../crates/nova-cli/src/lsp.rs) |
| PKG-002 new/init, add/remove/tree/update, watch, fix, explain|`로컬 추가`|`순환 추가`|실패 시 manifest 보존|[dependencies.rs](../../crates/nova-cli/src/dependencies.rs) |
| LANG-005 십진 최소 폭|`{n:04}`|`{n:00}`|부호 포함 폭과 범위 진단|[scanner.rs](../../crates/nova-lexer/src/scanner.rs) [parser.rs](../../crates/nova-parser/src/parser.rs) [lib.rs](../../crates/nova-hir/src/lib.rs) [lib.rs](../../crates/nova-typecheck/src/lib.rs) [lower.rs](../../crates/nova-mir/src/lower.rs) [emit.rs](../../crates/nova-codegen-llvm/src/emit.rs) |
| TEST-001 0.2 이관과 범위 서명|`구판 print 이관`|`판본 충돌`|기존 출력과 같고 재적용 차이 없음|[main.rs](../../crates/nova-cli/src/main.rs) [version.rs](../../crates/nova-cli/src/version.rs) |

## 0.3.0 · 타입·수명

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| MEM-002 경로별 소유자와 뷰 추적|`마지막 읽기 후 변경`|`뷰 사용 전 재할당`|탈출과 무효화 차단|[validate.rs](../../crates/nova-mir/src/validate.rs) [captures.rs](../../crates/nova-mir/src/captures.rs) |
| TYPE-005 공개 서명과 제약 해석 고정|`유일한 제약`|`순환 제약`|순환 경로 진단|[interfaces.rs](../../crates/nova-typecheck/src/interfaces.rs) |
| ERR-002 try와 조기 반환의 Drop 순서|`실패 전파`|`이미 이동한 자원 정리`|각 생존 자원 역순 한 번|[lower.rs](../../crates/nova-mir/src/lower.rs) |
| LANG-006 어휘 범위 정리|`파일 닫기 등록`|`등록 뒤 소유권 이동`|중복 정리 거부|[parser.rs](../../crates/nova-parser/src/parser.rs) [lower.rs](../../crates/nova-mir/src/lower.rs) |

## 0.4.0 · 컬렉션·표준 기반

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| STD-003 길이와 용량, 뷰 구분|`길이 2에 원소 둘`|`길이 불일치`|고정 크기 불일치 정적 거부|[arrays.rs](../../crates/nova-typecheck/src/arrays.rs) |
| STD-004 최소 이름 집합|`명시 use로 가리기`|`실패한 use`|내장으로 오류 은폐 금지|[lib.rs](../../crates/nova-resolve/src/lib.rs) |
| STD-005 텍스트·파일·경로와 반복|`UTF-8 왕복`|`손상된 바이트`|오류와 자원 반환|[lib.rs](../../crates/nova-runtime/src/lib.rs) |

## 0.5.0 · 객체 계약

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| OOP-003 접근 권한 분리|`읽기 전용 조회`|`읽기 전용 증가`|쓰기 권한 진단|[aggregates.rs](../../crates/nova-typecheck/src/aggregates.rs) |
| OOP-004 toString, equals, hashCode 계약|`동일 필드 값`|`비교 불가 필드`|동등한 값의 해시 일치|[generic_structs.rs](../../crates/nova-typecheck/src/generic_structs.rs) |
| OOP-005 고정 기호와 유일 후보|`로컬 타입 덧셈`|`양쪽 동률`|모호성 진단|[overloads.rs](../../crates/nova-typecheck/src/overloads.rs) |
| OOP-006 부모와 자식의 동일 객체|`유효 override`|`sealed 재정의`|실제 타입 정리 한 번|[lib.rs](../../crates/nova-hir/src/lib.rs) [lower.rs](../../crates/nova-mir/src/lower.rs) |
| OOP-007 명시적 충돌 해소|`고유 기본 구현`|`기본 구현 둘`|구현 요구 진단|[interfaces.rs](../../crates/nova-typecheck/src/interfaces.rs) |

## 0.6.0 · 동시성 경계

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| ASYNC-002 공유와 이동 구별|`소유권 이전`|`지역 뷰 전송`|경쟁 가능한 캡처 거부|[captures.rs](../../crates/nova-mir/src/captures.rs) |
| ASYNC-003 부모 종료 전 join|`자식 정상 종료`|`취소된 대기`|자원과 작업자 잔류 없음|[lib.rs](../../crates/nova-runtime/src/lib.rs) |

## 0.7.0 · 네이티브 품질

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| OPT-001 관측 의미 보존|`안전한 상수식`|`미선택 분기 overflow`|O0와 O2 관측 일치|[emit.rs](../../crates/nova-codegen-llvm/src/emit.rs) |
| COMP-004 의존 키와 소스 매핑|`본문만 수정`|`타깃 변경 후 캐시 재사용`|깨끗한 빌드와 의미 일치|[cache.rs](../../crates/nova-driver/src/cache.rs) |
| FFI-002 소유권 해제 계약|`정상 close`|`폐기한 핸들`|오류 코드로 차단|[foreign.rs](../../crates/nova-typecheck/src/foreign.rs) |
| OS-001 COFF와 ELF 계약|`동일 타깃 링크`|`타깃 혼용`|링크 전 오류|[toolchain.rs](../../crates/nova-codegen-llvm/src/toolchain.rs) |

## 0.8.0 · 프로젝트와 도구

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| PKG-003 다중 패키지 고정|`동일 lock 재빌드`|`서로 충돌하는 버전`|결정적 충돌 경로|[lock.rs](../../crates/nova-driver/src/package/lock.rs) |
| TOOL-003 시그니처, import, 인레이, 중단점|`유효 호출`|`모호한 후보 자동 선택`|선택 강제 없이 후보 표시|[lsp.rs](../../crates/nova-cli/src/lsp.rs) |

## 0.9.0 · 출시 후보 검증

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| SDK-001 한 모듈 비교|`동일 입력 재생`|`ABI 버전 불일치`|실행 전 불일치 검출|[runtime_abi.rs](../../crates/nova-cli/tests/runtime_abi.rs) |
| TEST-002 설치와 복구|`깨끗한 호스트`|`손상된 산출물`|배포 중단과 복구|[native_profiles.rs](../../crates/nova-cli/tests/native_profiles.rs) |

## 1.0.0 · 안정 계약

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| REL-001 사양과 지원 계약 봉인|`공개 API 재빌드`|`무통지 삭제`|호환성 검사 차단|[version.rs](../../crates/nova-cli/src/version.rs) |

## 1.0 이후 · 연구

| ID·목적|정상 예|반례|기대 관측|구현 경계 |
| ---|---|---|---|--- |
| SELF-001 단계별 대조|`동일 stage 결과`|`진단 불일치`|Rust 기준 유지|[lib.rs](../../crates/nova-driver/src/lib.rs) |
| ASYNC-004 중단점 수명|`소유 Future`|`일시 뷰 보존`|중단 경계 진단|[lower.rs](../../crates/nova-mir/src/lower.rs) |
| OS-002 ARM64 및 모바일|`실기기 왕복`|`잘못된 sysroot`|지원 승격 보류|[object.rs](../../crates/nova-codegen-llvm/src/object.rs) |
| PKG-004 배포와 회수|`잠긴 판본 복원`|`변조된 패키지`|설치 거부|[git.rs](../../crates/nova-driver/src/package/git.rs) |

## 개별 채택 비용

생산성, 실행 성능, 컴파일 성능, 안전성, 구현 용이성, 유지 용이성, 문법 일관성, 중복 회피, 호환성, 확장성 순이다. + 유리, − 불리, = 중립, ? 실측 필요. 현재 경로를 유지하거나 확장할 때의 설계 판단이고 실제 벤치마크 등급은 아니다.

| ID|앞 네 기준|중간 네 기준|마지막 두 기준|기존 방식과의 차이 또는 선택 이유 |
| ---|---|---|---|--- |
| COMP-001|+??+|==++|++|원문 재구성 가능성을 유지하며 오류 토큰 이후 동기화한다 |
| TYPE-001|+?=+|=+++|++|타입 별칭은 새 명목 타입을 만들지 않고 선언 범위에서 해석한다 |
| TYPE-002|+?−+|==++|++|누락 검사는 런타임 분기 전 태그 집합으로 수행한다 |
| TYPE-003|+?−+|−−++|++|제약을 만족한 구체 타입만 특수화해 호출 비용과 코드 크기를 대조한다 |
| TYPE-004|+?−+|−−++|=+|캡처 방식은 문맥 추론과 독립적으로 확인해 이동 중복을 막는다 |
| ERR-001|+?=+|++++|++|빈 값과 오류 payload를 별도 합 타입으로 전달한다 |
| MEM-001|=?−+|−−++|++|암시적 힙 복제보다 이동 후 사용 진단을 우선한다 |
| OOP-001|+?=+|==++|++|초기화 완료 전 self 노출을 막고 접근 권한을 생성자에서도 검사한다 |
| OOP-002|+?−=|−−+=|++|후보 동률을 선언 순서로 해소하지 않아 호출 의미를 보존한다 |
| COMP-002|=?−+|−=++|++|소스 단계 검사와 별개로 각 블록 종료 및 정리 유효성을 검증한다 |
| COMP-003|=?−=|−−++|++|별도 VM 없이 검증된 LLVM 객체 경로를 재사용한다 |
| RT-001|=??+|==++|++|오류 발생 지점과 원인을 보존해 계산 실패를 숨기지 않는다 |
| STD-001|+??+|−=++|++|뷰에는 저장소 해제 책임을 부여하지 않는다 |
| ASYNC-001|=??+|−−++|++|동기화 객체를 통한 접근만 공유하도록 계약을 좁힌다 |
| PKG-001|+??+|==++|++|원격 변경과 무관하게 고정된 입력을 재사용한다 |
| TOOL-001|+?==|+=++|++|자동 수정 실패 시 원본 보존을 우선한다 |
| FFI-001|+?=+|−−++|++|내부 소유자 표현과 공개 C 타입을 분리한다 |
| LANG-001|+??=|==++|++|고정 폭 checked 규칙을 상수와 실행에 공유한다 |
| LANG-002|+??=|−=+=|−+|기존 부호 해석이 바뀌므로 판본 선택을 요구한다 |
| LANG-003|+??+|−=+=|++|None 경로 외에는 대체식을 평가하지 않는다 |
| LANG-004|+??=|+=+−|++|기존 보간 경로에 명시 접두사만 추가해 중복 구현을 피한다 |
| STD-002|+??=|==+=|−+|구판 개행과 새 출력 계약을 모듈별로 보존한다 |
| TOOL-002|+??+|==++|++|추천은 최신 버전에 묶어 다른 문서에 적용되지 않게 한다 |
| PKG-002|+??+|==++|++|manifest 수정 전 전체 그래프가 유효해야 한다 |
| LANG-005|+??=|−=++|++|범용 서식 해석기 대신 정수 패딩만 허용해 출력 한도를 검증한다 |
| TEST-001|+?=+|==++|++|자동 이관 전후의 stdout 바이트 diff를 심사한다 |
| MEM-002|=?−+|−−++|−+|마지막 사용 추적은 안전한 재할당의 과잉 거부를 줄인다 |
| TYPE-005|+?−+|−=++|−+|공개 타입 후보를 제약별로 정규화해 순환을 보고한다 |
| ERR-002|+??+|−=++|++|실패 반환에서 아직 살아 있는 자원만 역순 해제한다 |
| LANG-006|+??+|−=+−|++|정리 등록이 기존 Drop과 중복되면 명시적 소유자 하나로 제한한다 |
| STD-003|+??+|−−+=|++|타입 길이와 실제 저장 위치를 분리해 스택 강제를 피한다 |
| STD-004|+?==|−=+=|−+|가리기 우선순위를 고정해 기존 이름 충돌을 제한한다 |
| STD-005|+??+|−=++|++|파일 실패는 소유자를 정리하고 오류 값을 반환한다 |
| OOP-003|+??+|−−+=|++|읽기와 쓰기를 별도 검사해 직접 필드 노출을 줄인다 |
| OOP-004|+?−=|−−+=|++|모든 필드에 연산이 있을 때만 파생해 수동 코드와 대조한다 |
| OOP-005|+?−=|−−=−|−=|기존 연산자 집합으로 제한해 파서와 도구의 중복을 막는다 |
| OOP-006|+??=|−−=−|−+|부모 레이아웃과 실제 타입의 Drop이 함께 검증될 때만 승격한다 |
| OOP-007|+?−=|−−=−|−+|여러 기본 구현을 암시적으로 섞지 않는다 |
| ASYNC-002|=?−+|−−++|−+|캡처의 전송 경계를 검사해 데이터 경쟁을 실행 전에 막는다 |
| ASYNC-003|+??+|−−+=|++|부모가 종료하기 전 자식의 자원 정리를 기다린다 |
| OPT-001|=??+|−−++|++|빠른 경로에서도 첫 실패와 부작용 순서를 고정한다 |
| COMP-004|+??=|−−++|++|stale 객체가 재사용되지 않도록 공개 서명과 도구 버전을 분리한다 |
| FFI-002|+??+|−−++|++|핸들을 해제하는 모듈과 생성 모듈을 일치시킨다 |
| OS-001|+??=|−−++|++|호스트별 객체 검증으로 잘못된 실행 파일 배포를 막는다 |
| PKG-003|+??+|−−++|++|전이 의존 변경을 lock에 기록해 복구할 수 있게 한다 |
| TOOL-003|+??=|−−++|++|독립 IDE 분석기보다 기존 타입 결과를 재사용한다 |
| SDK-001|+??=|−−++|++|외부 모듈을 교체하기 전에 소비자 출력과 해제를 대조한다 |
| TEST-002|+?=+|−=++|++|개발 환경에서 감춰진 설치 의존성을 빈 환경에서 찾는다 |
| REL-001|+?=+|==++|++|공개 계약 diff로 RC 이후 무단 변경을 방지한다 |
| SELF-001|=??=|−−=−|++|독립 구현 유지 비용을 감수할 만큼 단계별 재현성이 있는지 본다 |
| ASYNC-004|+??+|−−=−|=+|중단점 저장 비용과 취소 정리가 확정되기 전 문법을 동결하지 않는다 |
| OS-002|+??=|−−++|++|에뮬레이션 성공에 이어 실기기 ABI를 확인한다 |
| PKG-004|+??=|−−++|++|출처 확인과 회수 비용을 운영할 수 있을 때만 공개한다 |

[언어 계약의 공통 구현 규칙](language/COMPILER_IMPACT.md) 참조. 기존 승인 범위는 유지한다.
