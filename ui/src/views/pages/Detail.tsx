import * as React from "react";
import {
  PauseCircleOutlined,
  PlayCircleOutlined,
  SwapOutlined,
} from "@ant-design/icons";
import { Button, Spin, Modal } from "antd";
import { groupByMaterialIndexesTo2DArray } from "../utils/analyze";
import {
  TQuestionData,
  TQuestionItem,
  TSolutionData,
  TSolutionItem,
} from "../types";
import { QuestionItem } from "../components/question-item";
import { QuestionCollections } from "../components/question-collection";
import { useNavigate, useLocation } from "react-router-dom";
import { useSetting } from "../components/hooks";
import { useDisguise } from "../components/disguise";

import { getVscodeApi } from "../utils/vscodeApi";
import { ShenlunItem } from "../components/shenlun-item";

import "../style/detail.less";
import { isEssayCategory } from "../utils/constant";
import { useVscodeMessage } from "../hooks/useVscodeMessage";
import { formatStudyTime, useStudyTimer } from "../hooks/useStudyTimer";

const vscode = getVscodeApi();
let modalIs = false;

interface DetailLocationState {
  id?: number;
  paperId?: number | string;
  paperTitle?: string;
  type?: number;
  combineKey?: string;
  mode?: "quick" | "smart" | "real";
  smartYearScope?: number;
}

export const Detail = () => {
  const [modal, contextHolder] = Modal.useModal();
  const [isFirst, setFirst] = React.useState(false);
  const [startTime, setStartTime] = React.useState(0);
  const answerTimerRef = React.useRef(Date.now());
  const pausedAtRef = React.useRef<number | null>(null);
  const disguisePausedRef = React.useRef(false);
  const studyTimer = useStudyTimer();
  const [isPaused, setIsPaused] = React.useState(false);
  const { disguiseEnabled } = useDisguise();
  const [loading, setLoading] = React.useState(true);

  const [page, setPage] = React.useState<number>(1);
  const submitting = React.useRef(false);
  const questionContainer = React.useRef<HTMLDivElement>(null);
  const [currentQuestionIndex, setCurrentQuestionIndex] = React.useState(0);
  const [questionData, setQuestionData] = React.useState<TQuestionData>();
  const [solutionData, setSolutionData] = React.useState<TSolutionData>();
  const { setting, setSetting } = useSetting();
  const canUseSingleQuestionMode = !isEssayCategory(setting.categoryId);
  const singleQuestion = canUseSingleQuestionMode && setting.answerMode === "single";

  const navigate = useNavigate();
  const location = useLocation();
  const {
    id,
    paperId,
    paperTitle,
    type = 1,
    combineKey: defaultCombineKey = "",
    mode,
    smartYearScope,
  } =
    ((location.state || {}) as DetailLocationState);
  const [combineKey, setCombineKey] = React.useState(defaultCombineKey);

  React.useEffect(() => {
    getQuestion({
      category: setting.categoryId,
      id,
      paperId,
      combineKey,
      type,
      mode,
      smartYearScope,
    });
  }, []);

  React.useEffect(() => {
    if (isFirst) return;
    if ((questionData?.questions || []).length > 0) {
      const now = Date.now();
      setFirst(true);
      setStartTime(now);
      answerTimerRef.current = now;
      studyTimer.start();
    }
  }, [questionData?.questions, isFirst, studyTimer.start]);

  const getAnswerTime = React.useCallback(() => {
    const now = Date.now();
    const time = Math.max(
      0,
      Math.floor((now - answerTimerRef.current) / 1000),
    );
    answerTimerRef.current = now;
    return time;
  }, []);

  const getQuestion = ({
    category,
    id,
    paperId,
    combineKey,
    type = 1,
    mode,
    smartYearScope,
  }: {
    category?: string;
    id?: number;
    paperId?: number | string;
    combineKey?: string | null;
    type?: number;
    mode?: "quick" | "smart" | "real";
    smartYearScope?: number;
  }) => {
    setLoading(true);
    if (mode === "real") {
      vscode.postMessage({
        command: "getRealQuestion",
        postData: { category, paperId },
      });
      return;
    }
    if (mode === "smart") {
      vscode.postMessage({
        command: "getSmartQuestion",
        postData: { category, combineKey, yearScope: smartYearScope },
      });
      return;
    }
    if (mode === "quick" || type == 2) {
      vscode.postMessage({
        command: "getQuickQuestion",
        postData: { category, combineKey },
      });
      return;
    }
    vscode.postMessage({
      command: "getQuestion",
      postData: { category, id, combineKey },
    });
  };

  const onBack = () => {
    studyTimer.destroy();
    pausedAtRef.current = null;
    disguisePausedRef.current = false;
    setIsPaused(false);
    navigate(-1);
  };

  const onPause = () => {
    if (!studyTimer.isRunning) return;
    pausedAtRef.current = Date.now();
    disguisePausedRef.current = false;
    studyTimer.pause();
    setIsPaused(true);
  };

  const onResume = () => {
    const pausedAt = pausedAtRef.current;
    if (pausedAt !== null) {
      answerTimerRef.current += Date.now() - pausedAt;
      pausedAtRef.current = null;
    }
    disguisePausedRef.current = false;
    studyTimer.resume();
    setIsPaused(false);
  };

  // Auto-pause timer while in stealth disguise mode, and resume seamlessly on exit
  React.useEffect(() => {
    if (disguiseEnabled) {
      if (page === 1 && studyTimer.isRunning && !isPaused) {
        pausedAtRef.current = Date.now();
        disguisePausedRef.current = true;
        studyTimer.pause();
      }
      return;
    }
    if (disguisePausedRef.current) {
      disguisePausedRef.current = false;
      const pausedAt = pausedAtRef.current;
      if (pausedAt !== null) {
        answerTimerRef.current += Date.now() - pausedAt;
        pausedAtRef.current = null;
      }
      if (page === 1 && !isPaused) {
        studyTimer.resume();
      }
    }
  }, [disguiseEnabled, isPaused, page, studyTimer]);

  const answerChoice = (value: string | number, item: TQuestionItem, advance: boolean) => {
    if (page === 1) {
      const questionKey = String(item.globalId || item.id || "");
      setQuestionData((prev) => {
        if (!prev?.questions) return prev;
        return {
          ...prev,
          questions: prev.questions.map((question) => {
            const currentKey = String(question.globalId || question.id || "");
            if (currentKey !== questionKey) return question;
            return {
              ...question,
              userAnswer: {
                ...question.userAnswer,
                type: 201,
                choice: String(value),
              },
            };
          }),
        };
      });
      if (advance && item.type !== 2) {
        setCurrentQuestionIndex((current) =>
          Math.min(
            current + 1,
            Math.max((questionData?.questions?.length || 1) - 1, 0),
          ),
        );
      }
    }
    vscode.postMessage({
      command: "answer",
      inc: true,
      postData: {
        ...item,
        startTime: startTime,
        time: getAnswerTime(),
        combineKey: combineKey,
        category: setting.categoryId,
        answer: value,
        exerciseId: questionData?.exerciseId,
      },
    });
  };

  const onShenlunChange = (text: string, item: TQuestionItem | TSolutionItem) => {
    vscode.postMessage({
      command: "answer",
      inc: true,
      postData: {
        ...item,
        startTime: startTime,
        time: getAnswerTime(),
        combineKey: combineKey,
        category: setting.categoryId,
        answer: text,
        exerciseId: questionData?.exerciseId,
      },
    });
  };

  const submitAnswers = () => {
    if (submitting.current || loading || page !== 1) return;
    submitting.current = true;
    const totalTime = studyTimer.getElapsedSeconds();
    studyTimer.destroy();
    pausedAtRef.current = null;
    setIsPaused(false);
    setLoading(true);
    vscode.postMessage({
      command: "submit",
      postData: {
        startTime,
        combineKey,
        category: setting.categoryId,
        totalTime,
        difficulty: questionData?.difficulty,
      },
    });
  };

  const onSubmit = () => {
    if (submitting.current || loading || page !== 1) return;
    modal.confirm({ title: "确认提交", onOk: submitAnswers });
  };

  const questions = groupByMaterialIndexesTo2DArray(
    questionData?.questions || [],
  );

  const solutions = groupByMaterialIndexesTo2DArray(
    solutionData?.solutions || [],
  );

  const onJump = () => {
    vscode.postMessage({
      command: "jumpFenbi",
      postData: {
        category: setting.categoryId,
        exerciseId: questionData?.exerciseId,
      },
    });
  };

  const list: Array<TQuestionItem[] | TSolutionItem[]> =
    page === 1 ? questions : solutions;

  const questionEntries = canUseSingleQuestionMode
    ? questions.flatMap((group, groupIndex) =>
        group.map((item) => {
          const material = item.materialContent
            ? { content: item.materialContent }
            : questionData?.materials?.[groupIndex];
          return {
            item,
            materials: material === undefined ? [] : [material],
          };
        }),
      )
    : [];
  const currentQuestion = questionEntries[currentQuestionIndex];
  const displayGroups =
    page === 1 && singleQuestion
      ? currentQuestion
        ? [
            {
              items: [currentQuestion.item],
              materials: currentQuestion.materials,
              questionNumberOffset: currentQuestionIndex,
              index: 0,
              key: `single-${currentQuestionIndex}`,
            },
          ]
        : []
      : list.map((items, index) => ({
          items,
          materials: questionData?.materials || [],
          questionNumberOffset: 0,
          index,
          key: `${page}-${index}`,
        }));

  const toggleAnswerMode = () => {
    const nextMode = singleQuestion ? "all" : "single";
    if (nextMode === "single") setCurrentQuestionIndex(0);
    setSetting((prev) => ({ ...prev, answerMode: nextMode }));
    vscode.postMessage({
      command: "updateSettings",
      postData: { answerMode: nextMode },
    });
  };

  const moveQuestion = (offset: number) => {
    setCurrentQuestionIndex((current) =>
      Math.min(
        Math.max(current + offset, 0),
        Math.max(questionEntries.length - 1, 0),
      ),
    );
  };

  React.useEffect(() => {
    if (page !== 1 || !singleQuestion) return;
    window.scrollTo({ top: 0, behavior: "auto" });
  }, [singleQuestion, currentQuestionIndex, page]);

  useVscodeMessage((message) => {
    if (["getQuestion", "solution", "message"].includes(message.command)) setLoading(false);

    if (message.command === "getQuestion") {
      const data = message.data as TQuestionData;
      submitting.current = false;
      setQuestionData(data);
      setCombineKey(data.combineKey || "");
      setCurrentQuestionIndex(0);
    }
    if (message.command === "message") {
      submitting.current = false;
      if (modalIs) return;
      modal.error({
        title: "提示",
        content: (message.data as { message?: string })?.message || "",
        onOk: () => {
          modalIs = false;
        },
      });
      modalIs = true;
    }
    if (message.command === "solution") {
      studyTimer.destroy();
      pausedAtRef.current = null;
      setIsPaused(false);
      setPage(2);
      setSolutionData(message.data as TSolutionData);
    }
  });

  return (
    <div className="detail_page">
      <Spin tip="加载中..." spinning={loading}>
        <div className="question-container" ref={questionContainer}>
          <div className="top-bar">
            <Button size="small" type="text" onClick={onBack}>
              ‹ 返回
            </Button>
            {studyTimer.isStarted && page === 1 && (
              <Button
                size="small"
                className="study-timer-button"
                type="text"
                icon={isPaused ? <PlayCircleOutlined /> : <PauseCircleOutlined />}
                onClick={isPaused ? onResume : onPause}
                disabled={loading}
                title={isPaused ? "点击继续计时" : "点击暂停计时"}
                aria-label={isPaused ? "继续计时" : "暂停计时"}
              >
                {formatStudyTime(studyTimer.elapsedSeconds)}
              </Button>
            )}
            <span className="top-bar-spacer" />
            {page == 1 && (
              <Button
                size="small"
                type="primary"
                onClick={onSubmit}
              >
                交卷
              </Button>
            )}

            {page == 2 && (
              <Button size="small" onClick={onJump}>
                官网解析
              </Button>
            )}
          </div>
          {mode === "real" && paperTitle && (
            <div className="paper-answer-title">{paperTitle}</div>
          )}
          {page === 1 && canUseSingleQuestionMode && (
            <div className="answer-mode-row">
              <Button
                icon={<SwapOutlined aria-hidden="true" />}
                title={singleQuestion ? "切换为整页答题" : "切换为逐题答题"}
                onClick={toggleAnswerMode}
                disabled={loading || isPaused || !questionEntries.length}
              >
                答题模式：{singleQuestion ? "逐题答题" : "整页答题"}
              </Button>
            </div>
          )}
          {page == 2 && (
            <div className="answer-summary">
              答对题目数：{solutionData?.correctCount} /{" "}
              {solutionData?.questionCount}
              {solutionData?.totalTime !== undefined && (
                <span> · 总用时：{formatStudyTime(solutionData.totalTime)}</span>
              )}
              {solutionData?.difficulty !== undefined && (
                <span> · 难度：{solutionData.difficulty}</span>
              )}
            </div>
          )}

          <div style={{ height: "10px" }}></div>

          <QuestionCollections category={setting.categoryId}>
            {displayGroups.map((group) => {
              if (isEssayCategory(setting.categoryId)) {
                return (
                  <ShenlunItem
                    key={group.key}
                    onChange={onShenlunChange}
                    data={group.items}
                    index={group.index}
                    materials={group.materials}
                    disabled={isPaused}
                  />
                );
              }
              return (
                <QuestionItem
                  showSolution={page === 2}
                  key={group.key}
                  onChange={(event, item) => answerChoice(event.target.value, item, singleQuestion)}
                  controlled={page === 1}
                  data={group.items}
                  index={group.index}
                  materials={group.materials}
                  questionNumberOffset={group.questionNumberOffset}
                  disabled={isPaused}
                />
              );
            })}
          </QuestionCollections>

          {page === 1 &&
            singleQuestion &&
            questionEntries.length > 0 && (
              <div className="single-question-navigation">
                <Button
                  onClick={() => moveQuestion(-1)}
                  disabled={loading || isPaused || currentQuestionIndex === 0}
                >
                  上一题
                </Button>
                <span>
                  {currentQuestionIndex + 1} / {questionEntries.length}
                </span>
                <Button
                  onClick={() => moveQuestion(1)}
                  disabled={
                    loading ||
                    isPaused ||
                    currentQuestionIndex >= questionEntries.length - 1
                  }
                >
                  下一题
                </Button>
              </div>
            )}

          {page == 1 && (
            <Button
              size="small"
              type="primary"
              onClick={onSubmit}
            >
              交卷
            </Button>
          )}
        </div>
      </Spin>

      {contextHolder}
      <Modal
        open={isPaused}
        centered
        width="calc(100% - 24px)"
        style={{ maxWidth: 300 }}
        closable={false}
        maskClosable={false}
        keyboard={false}
        title="计时已暂停"
        footer={
          <Button size="small" type="primary" onClick={onResume}>
            继续做题
          </Button>
        }
      >
        <div style={{ opacity: 0.8 }}>
          已用时 {formatStudyTime(studyTimer.elapsedSeconds)}，点击继续后恢复答题与计时。
        </div>
      </Modal>
    </div>
  );
};
