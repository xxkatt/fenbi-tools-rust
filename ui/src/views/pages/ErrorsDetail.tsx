import * as React from "react";
import { PauseCircleOutlined, PlayCircleOutlined } from "@ant-design/icons";
import { Button, Modal, Pagination, Spin } from "antd";
import { RadioChangeEvent } from "antd/es/radio";
import { useLocation, useNavigate } from "react-router-dom";
import { groupByMaterialIndexesTo2DArray } from "../utils/analyze";
import {
  TMaterials,
  TQuestionItem,
  TSolutionData,
  TSolutionItem,
} from "../types";
import { QuestionItem } from "../components/question-item";
import { QuestionCollections } from "../components/question-collection";
import { PauseModal } from "../components/pause-modal";
import { useDisguise } from "../components/disguise";
import { getVscodeApi } from "../utils/vscodeApi";
import { SELECTENUM } from "../utils/constant";
import { useVscodeMessage } from "../hooks/useVscodeMessage";
import { formatStudyTime, useStudyTimer } from "../hooks/useStudyTimer";

import "../style/detail.less";

const vscode = getVscodeApi();
const ERROR_PAGE_SIZE = 10;
let modalIs = false;

interface ErrorsDetailLocationState {
  category?: string;
  categoryId?: number | string;
  errorTotal?: number;
  errorPageSize?: number;
  fallbackQuestionIds?: Array<number | string>;
  title?: string;
}

const getQuestionKey = (item: TQuestionItem) => {
  return String(item.globalId || item.id || "");
};

const buildGroupMaterials = (
  group: Array<TQuestionItem | TSolutionItem>,
): TMaterials[] => {
  return group.map((q) => {
    const content = q.materialContent;
    if (content === undefined) return null;
    return content ? { content } : null;
  });
};

export const ErrorsDetail = ({ collection = false }: { collection?: boolean }) => {
  const [modal, contextHolder] = Modal.useModal();
  const [loading, setLoading] = React.useState(true);
  const [viewMode, setViewMode] = React.useState<"question" | "solution">(
    "question",
  );
  const [questionData, setQuestionData] = React.useState<TSolutionData>();
  const [solutionData, setSolutionData] = React.useState<TSolutionData>();
  const [currentPage, setCurrentPage] = React.useState(1);
  const [currentQuestionIds, setCurrentQuestionIds] = React.useState<
    Array<number | string>
  >([]);
  const { disguiseEnabled } = useDisguise();
  const studyTimer = useStudyTimer({ disguised: disguiseEnabled });
  const isPaused = studyTimer.isPaused;

  const navigate = useNavigate();
  const location = useLocation();
  const {
    category = SELECTENUM.XINGCE,
    categoryId,
    errorTotal = 0,
    errorPageSize = ERROR_PAGE_SIZE,
    fallbackQuestionIds,
    title = collection ? "我的收藏" : "我的错题",
  } = (location.state || {}) as ErrorsDetailLocationState;
  const [total, setTotal] = React.useState(errorTotal);

  const loadPage = React.useCallback(
    (page: number) => {
      if (categoryId == null) {
        setLoading(false);
        modal.error({ title: "提示", content: "缺少知识点 ID" });
        return;
      }

      setLoading(true);
      setViewMode("question");
      setQuestionData(undefined);
      setSolutionData(undefined);
      setCurrentPage(page);
      vscode.postMessage({
        command: collection ? "getCollectionPracticeQuestion" : "getErrorPracticeQuestion",
        postData: {
          category,
          categoryId,
          page,
          limit: errorPageSize,
          total,
          fallbackQuestionIds,
        },
      });
    },
    [category, categoryId, collection, errorPageSize, fallbackQuestionIds, modal, total],
  );

  React.useEffect(() => {
    loadPage(1);
  }, []);

  const onBack = () => {
    studyTimer.destroy();
    navigate(-1);
  };

  const onPause = () => {
    if (!studyTimer.isRunning) return;
    studyTimer.pause();
  };

  const onResume = () => {
    studyTimer.resume();
  };

  const onAnswerChange = (event: RadioChangeEvent, item: TQuestionItem) => {
    if (viewMode !== "question") return;

    const time = studyTimer.consumeAnswerSeconds();

    setQuestionData((prev) => {
      if (!prev?.questions) return prev;

      return {
        ...prev,
        questions: prev.questions.map((question) => {
          if (getQuestionKey(question) !== getQuestionKey(item)) return question;

          return {
            ...question,
            answerTime: (question.answerTime ?? 0) + time,
            userAnswer: {
              type: 201,
              choice: String(event.target.value),
            },
          };
        }),
      };
    });

    vscode.postMessage({
      command: "answer",
      inc: Boolean(questionData?.combineKey),
      postData: {
        ...item,
        category,
        combineKey: questionData?.combineKey,
        exerciseId: questionData?.exerciseId,
        answer: event.target.value,
        time,
      },
    });
  };

  const onSubmit = () => {
    modal.confirm({
      title: "确认提交",
      onOk: () => {
        const totalTime = studyTimer.getElapsedSeconds();
        studyTimer.destroy();
        setLoading(true);
        vscode.postMessage({
          command: "gradePractice",
          postData: {
            practiceSession: questionData?.practiceSession,
            attempts: Object.fromEntries((questionData?.questions || []).map(item => [getQuestionKey(item), {choice: item.userAnswer?.choice, time: item.answerTime}])),
            category,
            categoryId,
            questionIds: currentQuestionIds,
            page: currentPage,
            limit: errorPageSize,
            total,
            totalTime,
          },
        });
      },
    });
  };

  useVscodeMessage((message) => {
    const questionCommand = collection ? "collectionPracticeQuestion" : "errorPracticeQuestion";
    if ([questionCommand, "message", "practiceGraded"].includes(message.command)) setLoading(false);

    if (message.command === "message") {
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

    if (message.command === questionCommand) {
      const data = message.data as TSolutionData;
      const pagination = data.errorPagination || {};
      setQuestionData(data);
      setSolutionData(undefined);
      setViewMode("question");
      setCurrentQuestionIds(pagination.questionIds || []);
      setTotal(Number(pagination.total) || data.questionCount || 0);
      setCurrentPage(Number(pagination.page) || currentPage);
      studyTimer.start();
      studyTimer.resetAnswerTimer();
    }

    if (message.command === "practiceGraded") showSolution(message.data as TSolutionData);
  });

  function showSolution(data: TSolutionData) {
    studyTimer.destroy();
    setViewMode("solution");
    setSolutionData(data);
  }

  const questions = groupByMaterialIndexesTo2DArray(
    questionData?.questions || [],
  );
  const solutions = groupByMaterialIndexesTo2DArray(
    solutionData?.solutions || [],
  );
  const list = viewMode === "question" ? questions : solutions;

  return (
    <div className="detail_page">
      <Spin tip="加载中..." spinning={loading}>
        <div className="question-container">
          <div className="top-bar">
            <Button size="small" type="text" onClick={onBack}>
              ‹ 返回
            </Button>
            {studyTimer.isStarted && viewMode === "question" && (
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
            {viewMode === "question" && (
              <Button
                size="small"
                type="primary"
                onClick={onSubmit}
              >
                交卷
              </Button>
            )}
          </div>

          <div>{title}</div>
          {viewMode === "solution" && (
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

          <QuestionCollections category={category} profileIds={collection}>
            {list.map((item, index) => {
              const groupMaterials = buildGroupMaterials(item);
              return (
                <QuestionItem
                  showSolution={viewMode === "solution"}
                  key={`${viewMode}-${currentPage}-${index}`}
                  onChange={onAnswerChange}
                  data={item}
                  index={index}
                  materials={groupMaterials}
                  disabled={isPaused}
                  questionNumberOffset={(currentPage - 1) * errorPageSize}
                />
              );
            })}
          </QuestionCollections>

          {total > errorPageSize && (
            <div className="error-practice-pagination">
              <Pagination
                size="small"
                current={currentPage}
                pageSize={errorPageSize}
                total={total}
                disabled={isPaused}
                showSizeChanger={false}
                onChange={loadPage}
              />
            </div>
          )}
        </div>
      </Spin>

      {contextHolder}
      <PauseModal
        open={isPaused}
        reason={studyTimer.pauseReason}
        elapsedSeconds={studyTimer.elapsedSeconds}
        onResume={onResume}
      />
    </div>
  );
};
