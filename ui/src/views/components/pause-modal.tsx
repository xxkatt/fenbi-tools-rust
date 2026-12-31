import * as React from "react";
import { Button, Modal } from "antd";
import { formatStudyTime, PauseReason } from "../hooks/useStudyTimer";

interface PauseModalProps {
  open: boolean;
  reason: PauseReason | null;
  elapsedSeconds: number;
  onResume: () => void;
}

const getPauseModalContent = (
  reason: PauseReason | null,
  elapsedSeconds: number,
) => {
  const formattedTime = formatStudyTime(elapsedSeconds);
  switch (reason) {
    case "away":
      return {
        title: "计时已自动暂停",
        description: `检测到离开或休眠，已自动暂停。已用时 ${formattedTime}，点击继续后恢复答题与计时。`,
      };
    case "idle":
      return {
        title: "计时已自动暂停",
        description: `长时间未操作，已自动暂停。已用时 ${formattedTime}，点击继续后恢复答题与计时。`,
      };
    default:
      return {
        title: "计时已暂停",
        description: `已用时 ${formattedTime}，点击继续后恢复答题与计时。`,
      };
  }
};

export const PauseModal: React.FC<PauseModalProps> = ({
  open,
  reason,
  elapsedSeconds,
  onResume,
}) => {
  const { title, description } = getPauseModalContent(reason, elapsedSeconds);

  return (
    <Modal
      open={open}
      width="calc(100% - 24px)"
      style={{ top: 84, maxWidth: 300 }}
      closable={false}
      maskClosable={false}
      keyboard={false}
      title={title}
      footer={
        <Button size="small" type="primary" onClick={onResume}>
          继续做题
        </Button>
      }
    >
      <div style={{ opacity: 0.8 }}>{description}</div>
    </Modal>
  );
};
