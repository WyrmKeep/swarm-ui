# MAST: why multi-agent systems fail

Source: Cemri et al., "Why Do Multi-Agent LLM Systems Fail?", arXiv 2503.13657, https://arxiv.org/abs/2503.13657.
The paper names 14 failure modes in 3 categories (MAST, the Multi-Agent System Failure Taxonomy). Two annotators who labelled traces with it agreed with Cohen's kappa 0.88.
Names and definitions below are the paper's own wording. `label.py` reads the codes from the table rows of this file.

## FC1 System design issues

Failures that come from how the system is designed: its architecture, its conversation management, unclear task specifications or violated constraints, and inadequate role definition or adherence.

| Code | Name | Definition |
| --- | --- | --- |
| FM-1.1 | Disobey task specification | Failure to adhere to the specified constraints or requirements of a given task, leading to suboptimal or incorrect outcomes. |
| FM-1.2 | Disobey role specification | Failure to adhere to the defined responsibilities and constraints of an assigned role, potentially leading to an agent behaving like another. |
| FM-1.3 | Step repetition | Unnecessary reiteration of previously completed steps in a process, potentially causing delays or errors in task completion. |
| FM-1.4 | Loss of conversation history | Unexpected context truncation, disregarding recent interaction history and reverting to an antecedent conversational state. |
| FM-1.5 | Unaware of termination conditions | Lack of recognition or understanding of the criteria that should trigger the termination of the agents' interaction, potentially leading to unnecessary continuation. |

## FC2 Inter-agent misalignment

Failures that come from ineffective communication, poor collaboration, conflicting behaviours among agents, and gradual derailment from the initial task.

| Code | Name | Definition |
| --- | --- | --- |
| FM-2.1 | Conversation reset | Unexpected or unwarranted restarting of a dialogue, potentially losing context and progress made in the interaction. |
| FM-2.2 | Fail to ask for clarification | Inability to request additional information when faced with unclear or incomplete data, potentially resulting in incorrect actions. |
| FM-2.3 | Task derailment | Deviation from the intended objective or focus of a given task, potentially resulting in irrelevant or unproductive actions. |
| FM-2.4 | Information withholding | Failure to share or communicate important data or insights that an agent possess and could impact decision-making of other agents if shared. |
| FM-2.5 | Ignored other agent's input | Disregarding or failing to adequately consider input or recommendations provided by other agents in the system, potentially leading to suboptimal decisions or missed opportunities for collaboration. |
| FM-2.6 | Reasoning-action mismatch | Discrepancy between the logical reasoning process and the actual actions taken by the agent, potentially resulting in unexpected or undesired behaviors. |

## FC3 Task verification

Failures from premature termination and from insufficient mechanisms to guarantee the accuracy, completeness and reliability of the interaction's outcome.

| Code | Name | Definition |
| --- | --- | --- |
| FM-3.1 | Premature termination | Ending a dialogue, interaction or task before all necessary information has been exchanged or objectives have been met, potentially resulting in incomplete or incorrect outcomes. |
| FM-3.2 | No or incomplete verification | (Partial) omission of proper checking or confirmation of task outcomes or system outputs, potentially allowing errors or inconsistencies to propagate undetected. |
| FM-3.3 | Incorrect verification | Failure to adequately validate or cross-check crucial information or decisions during the iterations, potentially leading to errors or vulnerabilities in the system. |
